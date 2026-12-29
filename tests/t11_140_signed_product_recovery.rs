//! T11.140.3 — shared certified signed-product recovery and Karatsuba
//! reconstruction through the existing normal-form and exact-verifier layer.
//!
//! Positive coverage: conditional negation (signed and word modes), signed
//! differences in both sign orientations, the signed-product expansion and
//! sign/magnitude-product relation, Karatsuba reconstruction, cross-shape reuse
//! through the one core verifier, and first-class relationship verification.
//!
//! Negative controls: wrong sign, missing mask/bit links, negative or missing
//! magnitude witnesses, width mismatch, malformed constants, role/monomial
//! mismatches, tight budgets, contradictory facts, concrete pointwise models
//! without semantics, and a source scan for target/modulus/register literals.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::arith_derive::ObstructionRefusal;
use tekmerion::tools::arith_derive::{
    certify_normal_form, discover_relationships, ArithmeticNormalForm, Budgets,
    CertifiedNormalForm, ConditionalNegationForm, ExactInt, Fraction, KaratsubaReconstructionForm,
    LinearForm, MachineSemantics, NormalFormBudget, NormalFormRefusal, RelationRefusalReason,
    RelationshipCandidate, RelationshipClass, RelationshipRefusal, SignedDifferenceForm,
    SignedMonomial, SignedProductExpansion, SignedProductForm, SuppliedNonnegativityWitness,
    VerificationEvidence, VerificationOutcome,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn rat(value: i64) -> Fraction {
    Fraction::from_i64(value)
}

fn int(value: i64) -> ExactInt {
    ExactInt::from_i64(value)
}

fn one() -> ExactInt {
    ExactInt::one()
}

fn pow2(bits: u32) -> ExactInt {
    ExactInt::one().shl(bits as u64)
}

fn small(terms: &[(&str, i64)], constant: i64) -> LinearForm {
    let mut form = LinearForm::zero();
    for (atom, coefficient) in terms {
        form.atom(atom, rat(*coefficient));
    }
    if constant != 0 {
        form = form.with_constant(rat(constant));
    }
    form
}

fn evaluate(form: &LinearForm, values: &[(String, ExactInt)]) -> Fraction {
    let mut total = form.constant().clone();
    for atom in form.atoms() {
        let value = values
            .iter()
            .find(|(name, _)| name == atom)
            .map(|(_, value)| value)
            .unwrap_or_else(|| panic!("missing value for atom {atom}"));
        total = total.add(
            &form
                .coefficient(atom)
                .mul(&Fraction::from_exact_int(value.clone())),
        );
    }
    total
}

fn nonneg(atom: &str, source: &str) -> SuppliedNonnegativityWitness {
    SuppliedNonnegativityWitness::new(atom, source)
}

fn semantics_with_witnesses(relations: Vec<LinearForm>, witnesses: &[String]) -> MachineSemantics {
    let mut semantics = MachineSemantics::new(relations);
    for atom in witnesses {
        semantics =
            semantics.with_nonnegativity(nonneg(atom, "synthetic machine semantics witness"));
    }
    semantics
}

fn witness_atoms(mut atoms: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for atom in atoms.drain(..) {
        if !out.contains(&atom) {
            out.push(atom);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Generic fixture builders (abstract roles only; no target or modulus literal)
// ---------------------------------------------------------------------------

fn difference_form(
    prefix: &str,
    width_bits: u32,
    minuend: &str,
    subtrahend: &str,
) -> SignedDifferenceForm {
    let difference = format!("{prefix}_d");
    let magnitude = format!("{prefix}_m");
    let sign_bit = format!("{prefix}_s");
    let sign_complement = format!("{prefix}_ns");
    let sign_mask = format!("{prefix}_mask");
    let masked_magnitude =
        SignedMonomial::new(format!("{prefix}_mm"), sign_bit.clone(), magnitude.clone());
    SignedDifferenceForm::new(
        width_bits,
        minuend,
        subtrahend,
        difference,
        magnitude,
        sign_bit,
        sign_complement,
        sign_mask,
        masked_magnitude,
    )
}

fn product_form(prefix: &str, width_bits: u32) -> SignedProductForm {
    let a0 = format!("{prefix}_a0");
    let a1 = format!("{prefix}_a1");
    let b0 = format!("{prefix}_b0");
    let b1 = format!("{prefix}_b1");
    let left = difference_form(&format!("{prefix}_l"), width_bits, &a1, &a0);
    let right = difference_form(&format!("{prefix}_r"), width_bits, &b0, &b1);
    let terms = SignedProductExpansion::new(
        SignedMonomial::new(format!("{prefix}_p10"), a1.clone(), b0.clone()),
        SignedMonomial::new(format!("{prefix}_p01"), a0.clone(), b1.clone()),
        SignedMonomial::new(format!("{prefix}_p11"), a1.clone(), b1.clone()),
        SignedMonomial::new(format!("{prefix}_p00"), a0.clone(), b0.clone()),
    );
    let signed_product = SignedMonomial::new(
        format!("{prefix}_D"),
        left.difference.clone(),
        right.difference.clone(),
    );
    let magnitude_product = SignedMonomial::new(
        format!("{prefix}_M"),
        left.magnitude.clone(),
        right.magnitude.clone(),
    );
    let sign_and = SignedMonomial::new(
        format!("{prefix}_sa"),
        left.sign_bit.clone(),
        right.sign_bit.clone(),
    );
    let product_sign_bit = format!("{prefix}_ps");
    let product_sign_complement = format!("{prefix}_nps");
    let product_sign_mask = format!("{prefix}_pmask");
    let product_masked_magnitude = SignedMonomial::new(
        format!("{prefix}_pm"),
        product_sign_bit.clone(),
        magnitude_product.atom.clone(),
    );
    let signed_magnitude_product = format!("{prefix}_SM");
    SignedProductForm {
        width_bits,
        a0,
        a1,
        b0,
        b1,
        left,
        right,
        terms,
        signed_product,
        magnitude_product,
        sign_and,
        product_sign_bit,
        product_sign_complement,
        product_sign_mask,
        product_masked_magnitude,
        signed_magnitude_product,
    }
}

fn karatsuba_form(
    prefix: &str,
    base_bits: u32,
    product: SignedProductForm,
) -> KaratsubaReconstructionForm {
    let base = pow2(base_bits);
    KaratsubaReconstructionForm::new(
        base_bits,
        base,
        product,
        format!("{prefix}_A"),
        format!("{prefix}_C"),
        format!("{prefix}_AC"),
    )
}

fn difference_witnesses(form: &SignedDifferenceForm) -> Vec<String> {
    witness_atoms(vec![
        form.magnitude.clone(),
        form.sign_bit.clone(),
        form.sign_complement.clone(),
    ])
}

fn product_witnesses(form: &SignedProductForm) -> Vec<String> {
    witness_atoms(vec![
        form.left.magnitude.clone(),
        form.left.sign_bit.clone(),
        form.left.sign_complement.clone(),
        form.right.magnitude.clone(),
        form.right.sign_bit.clone(),
        form.right.sign_complement.clone(),
        form.product_sign_bit.clone(),
        form.product_sign_complement.clone(),
        form.magnitude_product.atom.clone(),
    ])
}

fn difference_assignment(
    form: &SignedDifferenceForm,
    minuend: i64,
    subtrahend: i64,
) -> Vec<(String, ExactInt)> {
    let d = minuend - subtrahend;
    let m = d.abs();
    let s = if d < 0 { 1 } else { 0 };
    let ns = 1 - s;
    let bm1 = pow2(form.width_bits).sub(&one());
    let mask = bm1.mul(&int(s));
    let masked = int(s).mul(&int(m));
    vec![
        (form.minuend.clone(), int(minuend)),
        (form.subtrahend.clone(), int(subtrahend)),
        (form.difference.clone(), int(d)),
        (form.magnitude.clone(), int(m)),
        (form.sign_bit.clone(), int(s)),
        (form.sign_complement.clone(), int(ns)),
        (form.sign_mask.clone(), mask),
        (form.masked_magnitude.atom.clone(), masked),
    ]
}

fn product_assignment(
    form: &SignedProductForm,
    a0: i64,
    a1: i64,
    b0: i64,
    b1: i64,
) -> Vec<(String, ExactInt)> {
    let bm1 = pow2(form.width_bits).sub(&one());
    let left_d = a1 - a0;
    let left_m = left_d.abs();
    let left_s = if left_d < 0 { 1 } else { 0 };
    let left_ns = 1 - left_s;
    let right_d = b0 - b1;
    let right_m = right_d.abs();
    let right_s = if right_d < 0 { 1 } else { 0 };
    let right_ns = 1 - right_s;
    let product_sign = left_s ^ right_s;
    let product_sign_complement = 1 - product_sign;
    let magnitude_product = int(left_m).mul(&int(right_m));
    let product_masked = int(product_sign).mul(&magnitude_product);
    let signed_magnitude_product = magnitude_product.sub(&int(2).mul(&product_masked));
    let values = vec![
        (form.a0.clone(), int(a0)),
        (form.a1.clone(), int(a1)),
        (form.b0.clone(), int(b0)),
        (form.b1.clone(), int(b1)),
        (form.left.minuend.clone(), int(a1)),
        (form.left.subtrahend.clone(), int(a0)),
        (form.left.difference.clone(), int(left_d)),
        (form.left.magnitude.clone(), int(left_m)),
        (form.left.sign_bit.clone(), int(left_s)),
        (form.left.sign_complement.clone(), int(left_ns)),
        (form.left.sign_mask.clone(), bm1.mul(&int(left_s))),
        (
            form.left.masked_magnitude.atom.clone(),
            int(left_s).mul(&int(left_m)),
        ),
        (form.right.minuend.clone(), int(b0)),
        (form.right.subtrahend.clone(), int(b1)),
        (form.right.difference.clone(), int(right_d)),
        (form.right.magnitude.clone(), int(right_m)),
        (form.right.sign_bit.clone(), int(right_s)),
        (form.right.sign_complement.clone(), int(right_ns)),
        (form.right.sign_mask.clone(), bm1.mul(&int(right_s))),
        (
            form.right.masked_magnitude.atom.clone(),
            int(right_s).mul(&int(right_m)),
        ),
        (form.terms.a1b0.atom.clone(), int(a1).mul(&int(b0))),
        (form.terms.a0b1.atom.clone(), int(a0).mul(&int(b1))),
        (form.terms.a1b1.atom.clone(), int(a1).mul(&int(b1))),
        (form.terms.a0b0.atom.clone(), int(a0).mul(&int(b0))),
        (
            form.signed_product.atom.clone(),
            int(left_d).mul(&int(right_d)),
        ),
        (
            form.magnitude_product.atom.clone(),
            magnitude_product.clone(),
        ),
        (form.sign_and.atom.clone(), int(left_s).mul(&int(right_s))),
        (form.product_sign_bit.clone(), int(product_sign)),
        (
            form.product_sign_complement.clone(),
            int(product_sign_complement),
        ),
        (form.product_sign_mask.clone(), bm1.mul(&int(product_sign))),
        (
            form.product_masked_magnitude.atom.clone(),
            product_masked.clone(),
        ),
        (
            form.signed_magnitude_product.clone(),
            signed_magnitude_product,
        ),
    ];
    values
}

fn karatsuba_assignment(
    form: &KaratsubaReconstructionForm,
    a0: i64,
    a1: i64,
    b0: i64,
    b1: i64,
) -> Vec<(String, ExactInt)> {
    let mut values = product_assignment(&form.signed_product, a0, a1, b0, b1);
    let left_combined = int(a0).add(&form.base.mul(&int(a1)));
    let right_combined = int(b0).add(&form.base.mul(&int(b1)));
    let product = left_combined.mul(&right_combined);
    values.push((form.left_combined.clone(), left_combined));
    values.push((form.right_combined.clone(), right_combined));
    values.push((form.product.clone(), product));
    values
}

fn labeled_relation(form: &SignedProductForm, role: &str) -> LinearForm {
    form.labeled_relations("")
        .expect("form relations")
        .into_iter()
        .find(|(name, _)| name == role)
        .map(|(_, relation)| relation)
        .unwrap_or_else(|| panic!("missing labeled relation {role}"))
}

// ---------------------------------------------------------------------------
// 1. Conditional negation / sign mask
// ---------------------------------------------------------------------------

#[test]
fn conditional_negation_certifies_signed_and_word_forms() {
    let budget = NormalFormBudget::default();

    // Signed conditional negation: out = x - 2*(b*x).
    let masked = SignedMonomial::new("masked", "b", "x");
    let signed_form = ConditionalNegationForm::new(8, "x", "b", "nb", "mask", masked, "out");
    let semantics = semantics_with_witnesses(
        signed_form.relations().expect("relations"),
        &["b".to_string(), "nb".to_string()],
    );
    let certified = certify_normal_form(
        &ArithmeticNormalForm::ConditionalNegation(signed_form.clone()),
        &semantics,
        &budget,
    )
    .expect("signed conditional negation certifies");
    match certified {
        CertifiedNormalForm::ConditionalNegation(cert) => {
            assert_eq!(cert.form, signed_form);
            assert_eq!(cert.relations.len(), 3);
            assert!(cert.relations.iter().all(|entry| matches!(
                entry.evidence,
                VerificationEvidence::ExactLinearSpan { .. }
            )));
            assert_eq!(
                cert.value_relation,
                small(&[("out", 1), ("x", -1), ("masked", 2)], 0)
            );
            assert_eq!(cert.mask_relation, small(&[("mask", 1), ("b", -255)], 0));
            for (b, x, out, mask, masked_value) in
                [(0, 5, 5, 0, 0), (1, 5, -5, 255, 5), (1, 0, 0, 255, 0)]
            {
                let values = vec![
                    ("x".to_string(), int(x)),
                    ("b".to_string(), int(b)),
                    ("nb".to_string(), int(1 - b)),
                    ("mask".to_string(), int(mask)),
                    ("masked".to_string(), int(masked_value)),
                    ("out".to_string(), int(out)),
                ];
                for relation in signed_form.relations().unwrap() {
                    assert!(evaluate(&relation, &values).is_zero());
                }
            }
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }
    assert_eq!(
        ArithmeticNormalForm::ConditionalNegation(signed_form.clone())
            .relations()
            .unwrap(),
        signed_form.relations().unwrap()
    );

    // Word conditional negation with wrap and width range.
    let word_masked = SignedMonomial::new("masked_w", "b", "x");
    let word_form = ConditionalNegationForm::new(8, "x", "b", "nb", "mask", word_masked, "out")
        .with_wrap("wrap")
        .with_range_complement("range_rem");
    let word_witnesses = witness_atoms(vec![
        "b".to_string(),
        "nb".to_string(),
        "out".to_string(),
        "wrap".to_string(),
        "range_rem".to_string(),
    ]);
    let word_semantics =
        semantics_with_witnesses(word_form.relations().expect("relations"), &word_witnesses);
    let word_certified = word_semantics
        .certify_conditional_negation(&word_form, &budget)
        .expect("word conditional negation certifies");
    assert_eq!(word_certified.relations.len(), 4);
    assert_eq!(
        word_certified.value_relation,
        small(
            &[
                ("out", 1),
                ("wrap", 256),
                ("x", -1),
                ("mask", -1),
                ("masked_w", 2),
                ("b", -1),
            ],
            0
        )
    );
    for (b, x, out, wrap, mask, masked_value, range_rem) in [
        (0, 5, 5, 0, 0, 0, 250),
        (1, 5, 251, 0, 255, 5, 4),
        (1, 0, 0, 1, 255, 0, 255),
    ] {
        let values = vec![
            ("x".to_string(), int(x)),
            ("b".to_string(), int(b)),
            ("nb".to_string(), int(1 - b)),
            ("mask".to_string(), int(mask)),
            ("masked_w".to_string(), int(masked_value)),
            ("out".to_string(), int(out)),
            ("wrap".to_string(), int(wrap)),
            ("range_rem".to_string(), int(range_rem)),
        ];
        for relation in word_form.relations().unwrap() {
            assert!(evaluate(&relation, &values).is_zero());
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Signed difference
// ---------------------------------------------------------------------------

#[test]
fn signed_difference_certifies_both_sign_orientations() {
    let budget = NormalFormBudget::default();
    let form = difference_form("diff", 8, "x1", "x0");
    let semantics = semantics_with_witnesses(
        form.relations().expect("relations"),
        &difference_witnesses(&form),
    );
    let certified = certify_normal_form(
        &ArithmeticNormalForm::SignedDifference(form.clone()),
        &semantics,
        &budget,
    )
    .expect("signed difference certifies");
    match certified {
        CertifiedNormalForm::SignedDifference(cert) => {
            assert_eq!(cert.form, form);
            assert_eq!(cert.relations.len(), 4);
            assert!(cert.relations.iter().all(|entry| matches!(
                entry.evidence,
                VerificationEvidence::ExactLinearSpan { .. }
            )));
            assert_eq!(
                cert.difference_relation,
                small(&[("diff_d", 1), ("x1", -1), ("x0", 1)], 0)
            );
            assert_eq!(
                cert.sign_value_relation,
                small(&[("diff_d", 1), ("diff_m", -1), ("diff_mm", 2)], 0)
            );
            assert_eq!(
                cert.relation("conditional.sign_mask").unwrap().relation,
                small(&[("diff_mask", 1), ("diff_s", -255)], 0)
            );
            for (x1, x0, d, m, s) in [(10, 3, 7, 7, 0), (3, 10, -7, 7, 1), (5, 5, 0, 0, 0)] {
                let values = difference_assignment(&form, x1, x0);
                assert!(values
                    .iter()
                    .any(|(name, value)| name == "diff_d" && *value == int(d)));
                assert!(values
                    .iter()
                    .any(|(name, value)| name == "diff_m" && *value == int(m)));
                assert!(values
                    .iter()
                    .any(|(name, value)| name == "diff_s" && *value == int(s)));
                for relation in form.relations().unwrap() {
                    assert!(evaluate(&relation, &values).is_zero());
                }
            }
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }
    let via_method = semantics
        .certify_signed_difference(&form, &budget)
        .expect("method certifies");
    assert_eq!(via_method.form, form);
    assert_eq!(
        ArithmeticNormalForm::SignedDifference(form.clone())
            .relations()
            .unwrap(),
        form.relations().unwrap()
    );
}

// ---------------------------------------------------------------------------
// 3. Signed product identity and sign relation
// ---------------------------------------------------------------------------

#[test]
fn signed_product_certifies_expansion_and_sign_relation() {
    let budget = NormalFormBudget::default();
    let form = product_form("prod", 8);
    let semantics = semantics_with_witnesses(
        form.relations().expect("relations"),
        &product_witnesses(&form),
    );
    let certified = certify_normal_form(
        &ArithmeticNormalForm::SignedProduct(form.clone()),
        &semantics,
        &budget,
    )
    .expect("signed product certifies");
    match certified {
        CertifiedNormalForm::SignedProduct(cert) => {
            assert_eq!(cert.form, form);
            assert_eq!(cert.relations.len(), 14);
            assert!(cert.relations.iter().all(|entry| matches!(
                entry.evidence,
                VerificationEvidence::ExactLinearSpan { .. }
            )));
            assert_eq!(
                cert.expansion_relation,
                small(
                    &[
                        ("prod_D", 1),
                        ("prod_p10", -1),
                        ("prod_p01", -1),
                        ("prod_p11", 1),
                        ("prod_p00", 1),
                    ],
                    0
                )
            );
            assert_eq!(
                cert.sign_combination_relation,
                small(
                    &[
                        ("prod_ps", 1),
                        ("prod_l_s", -1),
                        ("prod_r_s", -1),
                        ("prod_sa", 2),
                    ],
                    0
                )
            );
            assert_eq!(
                cert.signed_magnitude_relation,
                small(&[("prod_D", 1), ("prod_SM", -1)], 0)
            );
            // Mixed signs: d_a = 4, d_b = -7, D = -28.
            let mixed = product_assignment(&form, 3, 7, 2, 9);
            for relation in form.relations().unwrap() {
                assert!(evaluate(&relation, &mixed).is_zero());
            }
            let d = mixed
                .iter()
                .find(|(name, _)| name == "prod_D")
                .unwrap()
                .1
                .clone();
            assert_eq!(d, int(-28));
            let signed_magnitude = mixed
                .iter()
                .find(|(name, _)| name == &form.signed_magnitude_product)
                .unwrap()
                .1
                .clone();
            assert_eq!(signed_magnitude, int(-28));
            assert_eq!(int(7 - 3).mul(&int(2 - 9)), int(-28));
            // Two negative differences: d_a = -5, d_b = -7, D = 35.
            let both_negative = product_assignment(&form, 7, 2, 2, 9);
            for relation in form.relations().unwrap() {
                assert!(evaluate(&relation, &both_negative).is_zero());
            }
            let d = both_negative
                .iter()
                .find(|(name, _)| name == "prod_D")
                .unwrap()
                .1
                .clone();
            assert_eq!(d, int(35));
            let signed_magnitude = both_negative
                .iter()
                .find(|(name, _)| name == &form.signed_magnitude_product)
                .unwrap()
                .1
                .clone();
            assert_eq!(signed_magnitude, int(35));
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }
    assert_eq!(
        ArithmeticNormalForm::SignedProduct(form.clone())
            .relations()
            .unwrap(),
        form.relations().unwrap()
    );
    let recovered = semantics
        .recover_signed_product_forms(&form, None, &budget)
        .expect("recover product forms");
    assert_eq!(recovered.product.form, form);
    assert!(recovered.karatsuba.is_none());
    assert_eq!(recovered.forms().len(), 1);
    assert_eq!(recovered.forms()[0].kind(), "signed_product");
    assert_eq!(
        recovered.render(),
        format!("signed_product: {}", form.render())
    );

    // First-class relationship through the existing discovery architecture.
    let candidate = RelationshipCandidate::SignedProduct { form: form.clone() };
    assert_eq!(candidate.class(), RelationshipClass::SignedProduct);
    assert_eq!(candidate.render(), form.render());
    assert!(matches!(
        candidate.linear_relation(),
        Err(RelationshipRefusal::CompositeCandidate {
            class: RelationshipClass::SignedProduct,
            relations: 14,
            ..
        })
    ));
    let expansion = labeled_relation(&form, "expansion");
    match semantics
        .verify_candidate(&candidate, &Budgets::default())
        .expect("no budget stop")
    {
        VerificationOutcome::Certified {
            relation,
            verification,
        } => {
            assert_eq!(relation, expansion);
            match verification {
                VerificationEvidence::CertifiedSignedProduct(certificate) => {
                    assert_eq!(certificate.form, form);
                    assert_eq!(certificate.relations.len(), 14);
                }
                other => panic!("expected certified signed product, got {other:?}"),
            }
        }
        other => panic!("expected certified signed product, got {other:?}"),
    }
    let discovered = discover_relationships(
        &[],
        &expansion,
        std::slice::from_ref(&candidate),
        &semantics,
    )
    .expect("discovery does not budget-stop")
    .expect("target is initially out of span");
    assert!(discovered.is_closed());
    assert_eq!(discovered.relationships.len(), 1);
    let relationship = &discovered.relationships[0];
    assert_eq!(relationship.class, RelationshipClass::SignedProduct);
    assert_eq!(relationship.relation, expansion);
    assert!(matches!(
        relationship.verification,
        VerificationEvidence::CertifiedSignedProduct(_)
    ));
}

// ---------------------------------------------------------------------------
// 4. Karatsuba reconstruction
// ---------------------------------------------------------------------------

#[test]
fn karatsuba_reconstruction_certifies_polynomial_identity() {
    let budget = NormalFormBudget::default();
    let product = product_form("kar", 8);
    let form = karatsuba_form("kar", 4, product);
    let semantics = semantics_with_witnesses(
        form.relations().expect("relations"),
        &product_witnesses(&form.signed_product),
    );
    let certified = certify_normal_form(
        &ArithmeticNormalForm::KaratsubaReconstruction(form.clone()),
        &semantics,
        &budget,
    )
    .expect("Karatsuba reconstruction certifies");
    match certified {
        CertifiedNormalForm::KaratsubaReconstruction(cert) => {
            assert_eq!(cert.form, form);
            assert_eq!(cert.relations.len(), 17);
            assert!(cert.relations.iter().all(|entry| matches!(
                entry.evidence,
                VerificationEvidence::ExactLinearSpan { .. }
            )));
            assert_eq!(
                cert.reconstruction_relation,
                small(
                    &[
                        ("kar_AC", 1),
                        ("kar_p00", -17),
                        ("kar_D", -16),
                        ("kar_p11", -272),
                    ],
                    0
                )
            );
            let values = karatsuba_assignment(&form, 1, 2, 3, 4);
            for relation in form.relations().unwrap() {
                assert!(evaluate(&relation, &values).is_zero());
            }
            let product_value = values
                .iter()
                .find(|(name, _)| name == "kar_AC")
                .unwrap()
                .1
                .clone();
            assert_eq!(product_value, int(33 * 67));
            // P0 + B*(P0 + P2 + D) + B^2*P2 with P0=3, P2=8, D=-1, B=16.
            assert_eq!(
                int(3)
                    .add(&int(16).mul(&int(3 + 8 - 1)))
                    .add(&int(256).mul(&int(8))),
                int(2211)
            );
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }
    let recovered = semantics
        .recover_signed_product_forms(&form.signed_product, Some(&form), &budget)
        .expect("recover product and Karatsuba forms");
    assert_eq!(recovered.product.form, form.signed_product);
    assert_eq!(recovered.karatsuba.as_ref().unwrap().form, form);
    let kinds: Vec<&str> = recovered.forms().iter().map(|form| form.kind()).collect();
    assert_eq!(kinds, vec!["signed_product", "karatsuba_reconstruction"]);
    let via_method = semantics
        .certify_karatsuba_reconstruction(&form, &budget)
        .expect("method certifies");
    assert_eq!(via_method.form, form);
    assert_eq!(
        ArithmeticNormalForm::KaratsubaReconstruction(form.clone())
            .relations()
            .unwrap(),
        form.relations().unwrap()
    );
}

// ---------------------------------------------------------------------------
// 5. Cross-shape / cross-family reuse
// ---------------------------------------------------------------------------

#[test]
fn shared_certifier_reuses_forms_across_two_shapes() {
    let budget = NormalFormBudget::default();

    // Shape A: 64-bit rectangular multiplication.
    let product_a = product_form("mul", 64);
    let karatsuba_a = karatsuba_form("mul", 64, product_a.clone());
    let semantics_a = semantics_with_witnesses(
        karatsuba_a.relations().expect("relations"),
        &product_witnesses(&product_a),
    );
    let certified_a = semantics_a
        .recover_signed_product_forms(&product_a, Some(&karatsuba_a), &budget)
        .expect("shape A certifies");
    assert_eq!(certified_a.product.relations.len(), 14);
    assert_eq!(certified_a.karatsuba.as_ref().unwrap().relations.len(), 17);

    // Shape B: 32-bit Montgomery-style product/reduction context.  The same
    // generic forms are built with different roles, width and base; the
    // semantics additionally carries exact reduction/quotient facts unrelated
    // to the product identities, and the same one core verifier certifies it.
    let product_b = product_form("red", 32);
    let karatsuba_b = karatsuba_form("red", 32, product_b.clone());
    let mut facts_b = karatsuba_b.relations().expect("relations");
    facts_b.push(small(&[("t_hi", 1), ("res", -1), ("q", -1)], 0));
    facts_b.push(small(&[("q", 1), ("q_low", -1)], 0));
    let mut witnesses_b = product_witnesses(&product_b);
    witnesses_b.extend([
        "t_hi".to_string(),
        "res".to_string(),
        "q".to_string(),
        "q_low".to_string(),
    ]);
    let witnesses_b = witness_atoms(witnesses_b);
    let semantics_b = semantics_with_witnesses(facts_b, &witnesses_b);
    let certified_b = certify_normal_form(
        &ArithmeticNormalForm::SignedProduct(product_b.clone()),
        &semantics_b,
        &budget,
    )
    .expect("shape B product certifies");
    assert_eq!(certified_b.kind(), "signed_product");
    let certified_b_karatsuba = certify_normal_form(
        &ArithmeticNormalForm::KaratsubaReconstruction(karatsuba_b.clone()),
        &semantics_b,
        &budget,
    )
    .expect("shape B Karatsuba certifies");
    assert_eq!(certified_b_karatsuba.kind(), "karatsuba_reconstruction");
    // The two shapes use distinct values, widths and bases but the same shared
    // form types and one core verifier.
    assert_ne!(product_a.a0, product_b.a0);
    assert_ne!(karatsuba_a.base, karatsuba_b.base);
    // One form record reused against a second semantics context: reorder the
    // facts and add unrelated exact facts; the same certification succeeds.
    let mut facts_a2 = product_a.relations().expect("relations");
    facts_a2.reverse();
    facts_a2.push(small(&[("extra_a", 1), ("extra_b", -1)], 0));
    let semantics_a2 = semantics_with_witnesses(facts_a2, &product_witnesses(&product_a));
    let reused = certify_normal_form(
        &ArithmeticNormalForm::SignedProduct(product_a.clone()),
        &semantics_a2,
        &budget,
    )
    .expect("form record reused against reordered semantics");
    match (certified_a.product.relations.len(), reused) {
        (14, CertifiedNormalForm::SignedProduct(cert)) => {
            assert_eq!(cert.relations.len(), 14);
            assert!(cert.relations.iter().all(|entry| matches!(
                entry.evidence,
                VerificationEvidence::ExactLinearSpan { .. }
            )));
        }
        _ => panic!("unexpected reuse outcome"),
    }
}

// ---------------------------------------------------------------------------
// 6. Fail-closed refusals: wrong sign and missing links
// ---------------------------------------------------------------------------

#[test]
fn signed_forms_refuse_wrong_sign_and_missing_links() {
    let budget = NormalFormBudget::default();
    let form = product_form("bad", 8);
    let witnesses = product_witnesses(&form);
    let labeled = form.labeled_relations("").expect("relations");

    // Wrong sign in the signed-difference value relation.
    let mut wrong_sign_facts: Vec<LinearForm> = Vec::new();
    for (role, relation) in &labeled {
        if role == "left.conditional.value" {
            wrong_sign_facts.push(small(
                &[("bad_l_d", 1), ("bad_l_m", 1), ("bad_l_mm", -2)],
                0,
            ));
        } else {
            wrong_sign_facts.push(relation.clone());
        }
    }
    let wrong_sign_semantics = semantics_with_witnesses(wrong_sign_facts, &witnesses);
    match certify_normal_form(
        &ArithmeticNormalForm::SignedProduct(form.clone()),
        &wrong_sign_semantics,
        &budget,
    ) {
        Err(NormalFormRefusal::RelationNotCertified { reason, .. }) => assert!(matches!(
            reason,
            RelationRefusalReason::NotEntailed { .. }
                | RelationRefusalReason::FalseUnderFacts { .. }
        )),
        other => panic!("wrong sign must refuse, got {other:?}"),
    }

    // Wrong computed magnitude-product sign: the product is negated.
    let mut wrong_product_sign: Vec<LinearForm> = Vec::new();
    for (role, relation) in &labeled {
        if role == "signed_magnitude" {
            wrong_product_sign.push(small(&[("bad_D", 1), ("bad_SM", 1)], 0));
        } else {
            wrong_product_sign.push(relation.clone());
        }
    }
    let wrong_product_sign_semantics = semantics_with_witnesses(wrong_product_sign, &witnesses);
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(form.clone()),
            &wrong_product_sign_semantics,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. }
                | RelationRefusalReason::FalseUnderFacts { .. },
            ..
        })
    ));

    // Missing mask/bit link: drop the sign-mask relation of one factor.
    let missing_mask_facts: Vec<LinearForm> = labeled
        .iter()
        .filter(|(role, _)| role != "left.conditional.sign_mask")
        .map(|(_, relation)| relation.clone())
        .collect();
    let missing_mask_semantics = semantics_with_witnesses(missing_mask_facts, &witnesses);
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(form.clone()),
            &missing_mask_semantics,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        })
    ));

    // Missing bit-domain link: drop b + (1-b) = 1.
    let missing_domain_facts: Vec<LinearForm> = labeled
        .iter()
        .filter(|(role, _)| role != "left.conditional.bit_domain")
        .map(|(_, relation)| relation.clone())
        .collect();
    let missing_domain_semantics = semantics_with_witnesses(missing_domain_facts, &witnesses);
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(form.clone()),
            &missing_domain_semantics,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        })
    ));

    // Negative magnitude witness fails closed.
    let mut negative_semantics = MachineSemantics::new(form.relations().expect("relations"));
    for atom in &witnesses {
        let lower = if atom == &form.left.magnitude {
            rat(-1)
        } else {
            rat(0)
        };
        negative_semantics = negative_semantics.with_nonnegativity(
            SuppliedNonnegativityWitness::new(atom, "test witness").with_lower(lower),
        );
    }
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(form.clone()),
            &negative_semantics,
            &budget
        ),
        Err(NormalFormRefusal::NegativeNonnegativityWitness { .. })
    ));

    // Missing magnitude witness fails closed.
    let missing_witness_semantics = semantics_with_witnesses(
        form.relations().expect("relations"),
        &witnesses
            .iter()
            .filter(|atom| *atom != &form.left.magnitude)
            .cloned()
            .collect::<Vec<_>>(),
    );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(form.clone()),
            &missing_witness_semantics,
            &budget
        ),
        Err(NormalFormRefusal::MissingNonnegativityWitness { atom, .. }) if atom == form.left.magnitude
    ));

    // Contradictory facts: the first relation (the 0/1 bit domain) is false
    // under b = 1 and 1 - b = 1.
    let diff = difference_form("contra", 8, "cx1", "cx0");
    let contradiction = MachineSemantics::new(vec![
        small(&[("contra_s", 1)], -1),
        small(&[("contra_ns", 1)], -1),
    ])
    .with_nonnegativity(nonneg("contra_m", "ok"))
    .with_nonnegativity(nonneg("contra_s", "ok"))
    .with_nonnegativity(nonneg("contra_ns", "ok"));
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedDifference(diff),
            &contradiction,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::FalseUnderFacts { .. },
            ..
        })
    ));

    // Concrete pointwise model with an empty fact set never certifies.
    let empty_with_witnesses = semantics_with_witnesses(vec![], &witnesses);
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(form.clone()),
            &empty_with_witnesses,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        })
    ));
}

// ---------------------------------------------------------------------------
// 7. Fail-closed refusals: widths, constants and role/monomial mismatches
// ---------------------------------------------------------------------------

#[test]
fn signed_forms_refuse_width_constant_and_role_mismatches() {
    let budget = NormalFormBudget::default();

    // Width mismatch between product and subform.
    let mut width_mismatch = product_form("wmis", 8);
    width_mismatch.left.width_bits = 7;
    let mismatch_semantics = semantics_with_witnesses(
        width_mismatch.relations().unwrap_or_default(),
        &product_witnesses(&width_mismatch),
    );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(width_mismatch),
            &mismatch_semantics,
            &budget
        ),
        Err(NormalFormRefusal::SignedFormWidthMismatch { .. })
    ));

    // Width out of budget range.
    let narrow_budget = NormalFormBudget {
        max_width_bits: 8,
        ..NormalFormBudget::default()
    };
    let wide = product_form("wide", 16);
    let wide_semantics = semantics_with_witnesses(
        wide.relations().expect("relations"),
        &product_witnesses(&wide),
    );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(wide),
            &wide_semantics,
            &narrow_budget
        ),
        Err(NormalFormRefusal::WidthOutOfRange { .. })
    ));

    // Malformed mask constant.
    let masked = SignedMonomial::new("cmask", "cb", "cx");
    let mut bad_mask = ConditionalNegationForm::new(8, "cx", "cb", "cnb", "cm", masked, "cout");
    bad_mask.mask_constant = int(7);
    let bad_mask_semantics = semantics_with_witnesses(
        bad_mask.relations().unwrap_or_default(),
        &["cb".to_string(), "cnb".to_string()],
    );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ConditionalNegation(bad_mask),
            &bad_mask_semantics,
            &budget
        ),
        Err(NormalFormRefusal::MalformedSignedConstant { .. })
    ));

    // Malformed Karatsuba base.
    let product = product_form("kbase", 8);
    let mut bad_base = karatsuba_form("kbase", 4, product.clone());
    bad_base.base = int(15);
    let base_semantics = semantics_with_witnesses(
        bad_base.relations().unwrap_or_default(),
        &product_witnesses(&product),
    );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::KaratsubaReconstruction(bad_base),
            &base_semantics,
            &budget
        ),
        Err(NormalFormRefusal::MalformedSignedConstant { .. })
    ));

    // Zero base width.
    let mut zero_base = karatsuba_form("kzero", 4, product.clone());
    zero_base.base_bits = 0;
    let zero_base_semantics = semantics_with_witnesses(
        zero_base.relations().unwrap_or_default(),
        &product_witnesses(&product),
    );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::KaratsubaReconstruction(zero_base),
            &zero_base_semantics,
            &budget
        ),
        Err(NormalFormRefusal::WidthOutOfRange { .. })
    ));

    // Malformed monomial role (swapped product term factors).
    let mut swapped = product_form("swap", 8);
    let stolen = swapped.terms.a0b0.clone();
    swapped.terms.a1b0 =
        SignedMonomial::new(swapped.terms.a1b0.atom.clone(), stolen.left, stolen.right);
    let swap_semantics = semantics_with_witnesses(
        swapped.relations().unwrap_or_default(),
        &product_witnesses(&swapped),
    );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(swapped),
            &swap_semantics,
            &budget
        ),
        Err(NormalFormRefusal::MonomialMismatch { .. })
    ));

    // Empty atom and duplicate role atom.
    let mut empty = difference_form("empty", 8, "ex1", "ex0");
    empty.difference.clear();
    let empty_semantics = semantics_with_witnesses(vec![], &difference_witnesses(&empty));
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedDifference(empty),
            &empty_semantics,
            &budget
        ),
        Err(NormalFormRefusal::EmptyAtom { .. })
    ));
    let mut duplicate = difference_form("dup", 8, "dx1", "dx0");
    duplicate.sign_complement = duplicate.sign_bit.clone();
    let duplicate_semantics = semantics_with_witnesses(vec![], &difference_witnesses(&duplicate));
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedDifference(duplicate),
            &duplicate_semantics,
            &budget
        ),
        Err(NormalFormRefusal::InvalidAtomRole { .. })
    ));

    // Karatsuba embedding a different signed-product form.
    let product_a = product_form("emba", 8);
    let product_b = product_form("embb", 8);
    let karatsuba_b = karatsuba_form("embb", 4, product_b);
    let semantics_a = semantics_with_witnesses(
        product_a.relations().expect("relations"),
        &product_witnesses(&product_a),
    );
    assert!(matches!(
        semantics_a.recover_signed_product_forms(&product_a, Some(&karatsuba_b), &budget),
        Err(NormalFormRefusal::SignedFormMismatch { .. })
    ));

    // Karatsuba role atom colliding with a signed-product role.
    let product_c = product_form("coll", 8);
    let mut colliding = karatsuba_form("coll", 4, product_c.clone());
    colliding.left_combined = product_c.a0.clone();
    let colliding_semantics = semantics_with_witnesses(
        colliding.relations().unwrap_or_default(),
        &product_witnesses(&product_c),
    );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::KaratsubaReconstruction(colliding),
            &colliding_semantics,
            &budget
        ),
        Err(NormalFormRefusal::InvalidAtomRole { .. })
    ));
}

// ---------------------------------------------------------------------------
// 8. Budgets, determinism and first-class relationship refusals
// ---------------------------------------------------------------------------

#[test]
fn signed_forms_are_bounded_deterministic_and_fail_closed_in_discovery() {
    let budget = NormalFormBudget::default();
    let form = product_form("bud", 8);
    let semantics = semantics_with_witnesses(
        form.relations().expect("relations"),
        &product_witnesses(&form),
    );

    // Relation budget: product needs 14 relations.
    let tight = NormalFormBudget {
        max_relations_per_form: 10,
        ..NormalFormBudget::default()
    };
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(form.clone()),
            &semantics,
            &tight
        ),
        Err(NormalFormRefusal::StepBudgetExceeded {
            limit: 10,
            needed: 14
        })
    ));

    // Linear solver atom budget stops with a typed budget reason.
    let tiny_atoms = NormalFormBudget {
        max_atoms: 1,
        ..NormalFormBudget::default()
    };
    let masked = SignedMonomial::new("tm", "tb", "tx");
    let neg_form = ConditionalNegationForm::new(8, "tx", "tb", "tnb", "tmask", masked, "tout");
    let neg_semantics = semantics_with_witnesses(
        neg_form.relations().expect("relations"),
        &["tb".to_string(), "tnb".to_string()],
    );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ConditionalNegation(neg_form.clone()),
            &neg_semantics,
            &tiny_atoms
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::Budget(_),
            ..
        })
    ));

    // Malformed budgets fail before any work.
    let invalid = NormalFormBudget {
        max_width_bits: 0,
        ..NormalFormBudget::default()
    };
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(form.clone()),
            &semantics,
            &invalid
        ),
        Err(NormalFormRefusal::InvalidBudget { .. })
    ));
    let over = NormalFormBudget {
        max_width_bits: 8192,
        ..NormalFormBudget::default()
    };
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::SignedProduct(form.clone()),
            &semantics,
            &over
        ),
        Err(NormalFormRefusal::InvalidBudget { .. })
    ));

    // Determinism: repeated certification yields equal records and renderings.
    let first = certify_normal_form(
        &ArithmeticNormalForm::SignedProduct(form.clone()),
        &semantics,
        &budget,
    )
    .expect("first certification");
    let second = certify_normal_form(
        &ArithmeticNormalForm::SignedProduct(form.clone()),
        &semantics,
        &budget,
    )
    .expect("second certification");
    assert_eq!(first, second);
    assert_eq!(first.form().render(), second.form().render());

    // First-class relationship refusals.
    let candidate = RelationshipCandidate::SignedProduct { form: form.clone() };
    let bad_wrong_sign = {
        let labeled = form.labeled_relations("").expect("relations");
        let mut facts = Vec::new();
        for (role, relation) in labeled {
            if role == "left.conditional.value" {
                facts.push(small(
                    &[("bud_l_d", 1), ("bud_l_m", 1), ("bud_l_mm", -2)],
                    0,
                ));
            } else {
                facts.push(relation);
            }
        }
        semantics_with_witnesses(facts, &product_witnesses(&form))
    };
    assert!(matches!(
        bad_wrong_sign
            .verify_candidate(&candidate, &Budgets::default())
            .expect("no budget stop"),
        VerificationOutcome::Refused(RelationshipRefusal::NotEntailed { .. })
            | VerificationOutcome::Refused(RelationshipRefusal::FalseUnderFacts { .. })
    ));
    // Budget stop propagates as Err(ObstructionRefusal::Budget(_)).
    let stop_budget = Budgets {
        max_atoms: 1,
        ..Budgets::default()
    };
    assert!(matches!(
        semantics.verify_candidate(&candidate, &stop_budget),
        Err(ObstructionRefusal::Budget(_))
    ));
    // Malformed candidate refuses with InvalidCandidate instead of certifying.
    let mut malformed = form.clone();
    malformed.left.width_bits = 4;
    let bad_candidate = RelationshipCandidate::SignedProduct { form: malformed };
    assert!(matches!(
        semantics
            .verify_candidate(&bad_candidate, &Budgets::default())
            .expect("no budget stop"),
        VerificationOutcome::Refused(RelationshipRefusal::InvalidCandidate { .. })
    ));
}

// ---------------------------------------------------------------------------
// 9. Generic code has no target/modulus/register literals
// ---------------------------------------------------------------------------

#[test]
fn signed_product_module_has_no_target_modulus_or_register_literals() {
    let source = fs::read_to_string(repo_root().join("src/tools/arith_derive/signed_product.rs"))
        .expect("read signed_product.rs");
    for needle in [
        "carry_s107",
        "sum_s107",
        "tomont_p256",
        "tomont_p384",
        "bignum_cmul_p256",
        "p256",
        "p384",
        "p521",
        "25519",
        "secp256k1",
        "p256k1",
        "sm2",
        "arm.",
        "x86.",
        "18446744069414584321",
        "18446744073709551615",
        "115792089210356248762697446949407573530086143415290314195533631308867097853951",
    ] {
        assert!(
            !source.contains(needle),
            "signed_product.rs must not special-case {needle:?}"
        );
    }
    for literal in [
        "\"x0\"", "\"x1\"", "\"x2\"", "\"sp\"", "\"lr\"", "\"pc\"", "\"r0\"", "\"rdi\"", "\"rax\"",
    ] {
        assert!(
            !source.contains(literal),
            "signed_product.rs must not contain register or atom-name literal {literal:?}"
        );
    }
}

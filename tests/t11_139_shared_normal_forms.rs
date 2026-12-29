//! T11.139.18 — shared certified arithmetic normal forms and compositional
//! semantic lifting.
//!
//! Positive coverage: both mask polarities as certified first-class
//! relationships, the four shared normal forms (quotient approximation,
//! residual bound, modular congruence, conditional correction), family front
//! ends for Montgomery arithmetic (shared `MontConstruction`), CMUL
//! (pseudo-Mersenne) and modular reduction (Barrett), and cross-family
//! transfer with one core verifier.
//!
//! Negative controls: missing/false facts, invalid mask widths/constants,
//! missing bound witnesses, invalid correction classes, unlinked mask carries,
//! tight budgets, tampered source certificates and concrete pointwise models
//! that must never certify a normal form.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::arith_derive::{
    certify_normal_form, derive_pseudo_mersenne, discover_relationships, lift_barrett_semantics,
    recover_cmul_normal_forms, recover_modular_reduction_forms_from_barrett, ArithmeticFamily,
    ArithmeticNormalForm, BasePoly, Budgets, CertifiedNormalForm, CmulFrontEndInput,
    ConditionalCorrectionForm, CongruenceModulus, CorrectionClass, CorrectionDirection, ExactInt,
    Fraction, LinearForm, MachineSemantics, MaskAndRow, MaskMeaning, MaskPolarity,
    ModularCongruenceForm, MontConstructionCore, MontCorrection, MontCorrectionRoles,
    MontOperation, MontProductRoles, MontReductionRoles, NormalFormBudget, NormalFormRefusal,
    QuotientApproximation, QuotientDecomposition, RelationRefusalReason, RelationshipCandidate,
    RelationshipClass, RelationshipRefusal, ResidualBound, ScalarWidth,
    SuppliedNonnegativityWitness, VerificationEvidence, VerificationOutcome,
};
use tekmerion::tools::quotient_calculus::BarrettCertificate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn rat(value: i64) -> Fraction {
    Fraction::from_i64(value)
}

fn ratio_exact(value: &ExactInt) -> Fraction {
    Fraction::from_exact_int(value.clone())
}

fn lf(terms: &[(&str, Fraction)], constant: ExactInt) -> LinearForm {
    let mut form = LinearForm::zero();
    for (atom, coefficient) in terms {
        form.atom(atom, coefficient.clone());
    }
    if !constant.is_zero() {
        form = form.with_constant(Fraction::from_exact_int(constant));
    }
    form
}

fn small(terms: &[(&str, i64)], constant: i64) -> LinearForm {
    let converted: Vec<(&str, Fraction)> = terms
        .iter()
        .map(|(atom, coefficient)| (*atom, rat(*coefficient)))
        .collect();
    lf(&converted, ExactInt::from_i64(constant))
}

fn zero() -> ExactInt {
    ExactInt::zero()
}

fn one() -> ExactInt {
    ExactInt::one()
}

fn int(value: i64) -> ExactInt {
    ExactInt::from_i64(value)
}

fn pow2(bits: u32) -> ExactInt {
    ExactInt::one().shl(bits as u64)
}

fn evaluate(form: &LinearForm, values: &[(&str, ExactInt)]) -> Fraction {
    let mut total = form.constant().clone();
    for atom in form.atoms() {
        let value = values
            .iter()
            .find(|(name, _)| name == atom)
            .map(|(_, value)| value)
            .unwrap_or_else(|| panic!("missing value for atom {atom}"));
        total = total.add(&form.coefficient(atom).mul(&ratio_exact(value)));
    }
    total
}

fn nonneg(atom: &str, source: &str) -> SuppliedNonnegativityWitness {
    SuppliedNonnegativityWitness::new(atom, source)
}

// ---------------------------------------------------------------------------
// 1. Certified mask meaning (both polarities)
// ---------------------------------------------------------------------------

fn direct_mask_fixture() -> (MachineSemantics, MaskMeaning, ExactInt, ExactInt, ExactInt) {
    let bits = 64u32;
    let base = pow2(bits);
    let bm1 = base.sub(&one());
    let k1 = ExactInt::from_u128(0xffff_ffff);
    let k2 = int(255);
    let semantics = MachineSemantics::new(vec![
        lf(&[("w", rat(1)), ("c", ratio_exact(&bm1).neg())], zero()),
        lf(&[("a1", rat(1)), ("c", ratio_exact(&k1).neg())], zero()),
        lf(&[("a2", rat(1)), ("c", ratio_exact(&k2).neg())], zero()),
    ]);
    let meaning = MaskMeaning::new(
        bits,
        "w",
        "c",
        MaskPolarity::Direct,
        vec![
            MaskAndRow {
                constant: k1.clone(),
                atom: "a1".to_string(),
            },
            MaskAndRow {
                constant: k2.clone(),
                atom: "a2".to_string(),
            },
        ],
    );
    (semantics, meaning, base, bm1, k1)
}

#[test]
fn certified_mask_meaning_covers_direct_and_complement_forms() {
    let (semantics, meaning, base, bm1, k1) = direct_mask_fixture();
    assert_eq!(base, pow2(64));
    let budget = NormalFormBudget::default();
    let certified = semantics
        .certify_mask_meaning(&meaning, &budget)
        .expect("direct mask meaning certifies");
    assert_eq!(certified.meaning, meaning);
    assert_eq!(
        certified.value_relation,
        lf(&[("w", rat(1)), ("c", ratio_exact(&bm1).neg())], zero())
    );
    assert_eq!(certified.and_rows.len(), 2);
    assert_eq!(certified.and_rows[0].row.constant, k1);
    assert_eq!(
        certified.and_rows[0].relation,
        lf(&[("a1", rat(1)), ("c", ratio_exact(&k1).neg())], zero())
    );
    for row in &certified.and_rows {
        assert!(matches!(
            row.evidence,
            VerificationEvidence::ExactLinearSpan { .. }
        ));
    }
    assert!(matches!(
        certified.value_evidence,
        VerificationEvidence::ExactLinearSpan { .. }
    ));

    // First-class relationship: verify_candidate certifies the composite and
    // discovery adopts its primary exact relation.
    let candidate = RelationshipCandidate::MaskMeaning {
        width_bits: meaning.width_bits,
        word_atom: meaning.word_atom.clone(),
        carry_atom: meaning.carry_atom.clone(),
        polarity: meaning.polarity,
        and_rows: meaning.and_rows.clone(),
    };
    assert_eq!(candidate.class(), RelationshipClass::MaskMeaning);
    assert_eq!(candidate.render(), meaning.render());
    assert!(matches!(
        candidate.linear_relation(),
        Err(RelationshipRefusal::CompositeCandidate {
            class: RelationshipClass::MaskMeaning,
            relations: 3,
            ..
        })
    ));
    match semantics
        .verify_candidate(&candidate, &Budgets::default())
        .expect("no budget stop")
    {
        VerificationOutcome::Certified {
            relation,
            verification,
        } => {
            assert_eq!(relation, certified.value_relation);
            match verification {
                VerificationEvidence::CertifiedMaskMeaning(certificate) => {
                    assert_eq!(certificate.meaning, meaning);
                    assert_eq!(certificate.and_rows.len(), 2);
                }
                other => panic!("expected certified mask meaning, got {other:?}"),
            }
        }
        other => panic!("expected certified mask meaning, got {other:?}"),
    }
    let target = certified.value_relation.clone();
    let discovered =
        discover_relationships(&[], &target, std::slice::from_ref(&candidate), &semantics)
            .expect("discovery does not budget-stop")
            .expect("target is initially out of span");
    assert!(discovered.is_closed());
    assert_eq!(discovered.relationships.len(), 1);
    let relationship = &discovered.relationships[0];
    assert_eq!(relationship.class, RelationshipClass::MaskMeaning);
    assert_eq!(relationship.relation, target);
    assert!(matches!(
        relationship.verification,
        VerificationEvidence::CertifiedMaskMeaning(_)
    ));

    // Complement / negated mask form: w = (2^width - 1) * (1 - c).
    let bits = 32u32;
    let base = pow2(bits);
    let bm1 = base.sub(&one());
    let k = int(7);
    let complement_semantics = MachineSemantics::new(vec![
        lf(&[("w", rat(1)), ("c", ratio_exact(&bm1))], bm1.neg()),
        lf(&[("a", rat(1)), ("c", ratio_exact(&k))], k.neg()),
    ]);
    let complement = MaskMeaning::new(
        bits,
        "w",
        "c",
        MaskPolarity::Complement,
        vec![MaskAndRow {
            constant: k.clone(),
            atom: "a".to_string(),
        }],
    );
    let certified = complement_semantics
        .certify_mask_meaning(&complement, &budget)
        .expect("complement mask meaning certifies");
    assert_eq!(
        certified.value_relation.constant(),
        &ratio_exact(&bm1.neg())
    );
    assert_eq!(certified.value_relation.coefficient("c"), ratio_exact(&bm1));
    assert_eq!(certified.and_rows.len(), 1);
    assert_eq!(
        certified.and_rows[0].relation,
        lf(&[("a", rat(1)), ("c", ratio_exact(&k))], k.neg())
    );
    let candidate = RelationshipCandidate::MaskMeaning {
        width_bits: complement.width_bits,
        word_atom: "w".to_string(),
        carry_atom: "c".to_string(),
        polarity: MaskPolarity::Complement,
        and_rows: complement.and_rows.clone(),
    };
    match complement_semantics
        .verify_candidate(&candidate, &Budgets::default())
        .expect("no budget stop")
    {
        VerificationOutcome::Certified { verification, .. } => {
            assert!(matches!(
                verification,
                VerificationEvidence::CertifiedMaskMeaning(_)
            ));
        }
        other => panic!("expected certified complement mask meaning, got {other:?}"),
    }
}

#[test]
fn mask_meaning_refusals_fail_closed() {
    let (semantics, meaning, _, _, _) = direct_mask_fixture();
    let budget = NormalFormBudget::default();

    // Missing one word_and fact.
    let missing = MaskMeaning::new(
        meaning.width_bits,
        "w",
        "c",
        MaskPolarity::Direct,
        vec![
            MaskAndRow {
                constant: meaning.and_rows[0].constant.clone(),
                atom: "a1".to_string(),
            },
            MaskAndRow {
                constant: meaning.and_rows[1].constant.clone(),
                atom: "missing_atom".to_string(),
            },
        ],
    );
    match semantics.certify_mask_meaning(&missing, &budget) {
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        }) => {}
        other => panic!("expected missing mask fact refused, got {other:?}"),
    }
    let candidate = RelationshipCandidate::MaskMeaning {
        width_bits: missing.width_bits,
        word_atom: missing.word_atom.clone(),
        carry_atom: missing.carry_atom.clone(),
        polarity: missing.polarity,
        and_rows: missing.and_rows.clone(),
    };
    assert!(matches!(
        semantics
            .verify_candidate(&candidate, &Budgets::default())
            .expect("no budget stop"),
        VerificationOutcome::Refused(RelationshipRefusal::NotEntailed {
            class: RelationshipClass::MaskMeaning,
            ..
        })
    ));

    // Wrong AND constant is not entailed.
    let wrong_constant = MaskMeaning::new(
        meaning.width_bits,
        "w",
        "c",
        MaskPolarity::Direct,
        vec![MaskAndRow {
            constant: int(999),
            atom: "a1".to_string(),
        }],
    );
    assert!(matches!(
        semantics.certify_mask_meaning(&wrong_constant, &budget),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        })
    ));

    // Contradictory facts: value row would derive 1 = 0.
    let pinned = MachineSemantics::new(vec![small(&[("w", 1)], -1), small(&[("c", 1)], 0)]);
    let false_meaning = MaskMeaning::new(4, "w", "c", MaskPolarity::Direct, vec![]);
    assert!(matches!(
        pinned.certify_mask_meaning(&false_meaning, &budget),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::FalseUnderFacts { .. },
            ..
        })
    ));
    let candidate = RelationshipCandidate::MaskMeaning {
        width_bits: 4,
        word_atom: "w".to_string(),
        carry_atom: "c".to_string(),
        polarity: MaskPolarity::Direct,
        and_rows: vec![],
    };
    assert!(matches!(
        pinned
            .verify_candidate(&candidate, &Budgets::default())
            .expect("no budget stop"),
        VerificationOutcome::Refused(RelationshipRefusal::FalseUnderFacts {
            class: RelationshipClass::MaskMeaning,
            ..
        })
    ));

    // Invalid width, out-of-range constant and duplicate atom fail closed.
    let zero_width = MaskMeaning::new(0, "w", "c", MaskPolarity::Direct, vec![]);
    assert!(matches!(
        semantics.certify_mask_meaning(&zero_width, &budget),
        Err(NormalFormRefusal::WidthOutOfRange { .. })
    ));
    let out_of_range = MaskMeaning::new(
        4,
        "w",
        "c",
        MaskPolarity::Direct,
        vec![MaskAndRow {
            constant: int(16),
            atom: "a".to_string(),
        }],
    );
    assert!(matches!(
        semantics.certify_mask_meaning(&out_of_range, &budget),
        Err(NormalFormRefusal::MaskConstantOutOfRange { .. })
    ));
    let duplicate = MaskMeaning::new(
        4,
        "w",
        "c",
        MaskPolarity::Direct,
        vec![MaskAndRow {
            constant: int(3),
            atom: "w".to_string(),
        }],
    );
    assert!(matches!(
        semantics.certify_mask_meaning(&duplicate, &budget),
        Err(NormalFormRefusal::InvalidAtomRole { .. })
    ));

    // Tight relation budget.
    let tight = NormalFormBudget {
        max_relations_per_form: 2,
        ..NormalFormBudget::default()
    };
    assert!(matches!(
        semantics.certify_mask_meaning(&meaning, &tight),
        Err(NormalFormRefusal::MaskRowLimitExceeded { rows: 2, limit: 1 })
    ));

    // Invalid width in the first-class candidate is a typed refusal.
    let bad_candidate = RelationshipCandidate::MaskMeaning {
        width_bits: 0,
        word_atom: "w".to_string(),
        carry_atom: "c".to_string(),
        polarity: MaskPolarity::Direct,
        and_rows: vec![],
    };
    assert!(matches!(
        semantics
            .verify_candidate(&bad_candidate, &Budgets::default())
            .expect("no budget stop"),
        VerificationOutcome::Refused(RelationshipRefusal::InvalidCandidate { .. })
    ));
}

// ---------------------------------------------------------------------------
// 2. Quotient approximation (simple and pseudo-Mersenne)
// ---------------------------------------------------------------------------

fn pseudo_mersenne_quotient_fixture() -> (MachineSemantics, QuotientApproximation) {
    let p = int(251);
    let semantics = MachineSemantics::new(vec![
        lf(&[("N", rat(1)), ("h", rat(-256)), ("l", rat(-1))], zero()),
        small(&[("q", 1), ("h", -1), ("k", -1)], 0),
        lf(
            &[
                ("R", rat(1)),
                ("l", rat(-1)),
                ("h", rat(-5)),
                ("k", rat(251)),
            ],
            zero(),
        ),
        lf(&[("N", rat(1)), ("q", rat(-251)), ("R", rat(-1))], zero()),
    ]);
    let form = QuotientApproximation::new(
        16,
        "N",
        "q",
        p,
        "R",
        QuotientDecomposition::RadixPseudoMersenne {
            radix_bits: 8,
            radix: int(256),
            delta: int(5),
            high: "h".to_string(),
            low: "l".to_string(),
            adjustment: "k".to_string(),
        },
    );
    (semantics, form)
}

#[test]
fn quotient_approximation_certifies_simple_and_pseudo_mersenne_forms() {
    let budget = NormalFormBudget::default();
    // Simple exact identity with a concrete instance 81 = 7*11 + 4.
    let fact = small(&[("N", 1), ("q", -11), ("r", -1)], 0);
    let semantics = MachineSemantics::new(vec![fact.clone()]);
    let form = QuotientApproximation::new(8, "N", "q", int(11), "r", QuotientDecomposition::None);
    let certified = certify_normal_form(
        &ArithmeticNormalForm::QuotientApproximation(form.clone()),
        &semantics,
        &budget,
    )
    .expect("simple quotient form certifies");
    match certified {
        CertifiedNormalForm::QuotientApproximation(cert) => {
            assert_eq!(cert.form, form);
            assert_eq!(cert.relations, vec![fact]);
            assert_eq!(cert.evidence.len(), 1);
            assert!(matches!(
                cert.evidence[0],
                VerificationEvidence::ExactLinearSpan { .. }
            ));
            assert!(evaluate(
                &cert.relations[0],
                &[("N", int(81)), ("q", int(7)), ("r", int(4))]
            )
            .is_zero());
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }

    // Pseudo-Mersenne decomposition p = 2^8 - 5, N = h*2^8 + l, q = h + k.
    let (semantics, form) = pseudo_mersenne_quotient_fixture();
    let certified = certify_normal_form(
        &ArithmeticNormalForm::QuotientApproximation(form.clone()),
        &semantics,
        &budget,
    )
    .expect("pseudo-Mersenne quotient form certifies");
    match certified {
        CertifiedNormalForm::QuotientApproximation(cert) => {
            assert_eq!(cert.form, form);
            assert_eq!(cert.relations.len(), 4);
            assert_eq!(cert.evidence.len(), 4);
            assert!(cert
                .evidence
                .iter()
                .all(|evidence| matches!(evidence, VerificationEvidence::ExactLinearSpan { .. })));
            // Concrete instance: h=3, l=4, k=1 -> q=4, N=772, R=-232.
            let values = [
                ("N", int(772)),
                ("h", int(3)),
                ("l", int(4)),
                ("q", int(4)),
                ("k", int(1)),
                ("R", int(-232)),
            ];
            for relation in &cert.relations {
                assert!(evaluate(relation, &values).is_zero());
            }
            assert_eq!(int(4).mul(&int(251)).add(&int(-232)), int(772));
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }

    // Missing decomposition fact fails closed.
    let partial = MachineSemantics::new(vec![
        lf(&[("N", rat(1)), ("h", rat(-256)), ("l", rat(-1))], zero()),
        small(&[("q", 1), ("h", -1), ("k", -1)], 0),
    ]);
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::QuotientApproximation(form.clone()),
            &partial,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        })
    ));

    // Internally inconsistent decomposition is refused before any search.
    let wrong = QuotientApproximation::new(
        16,
        "N",
        "q",
        int(251),
        "R",
        QuotientDecomposition::RadixPseudoMersenne {
            radix_bits: 8,
            radix: int(256),
            delta: int(4),
            high: "h".to_string(),
            low: "l".to_string(),
            adjustment: "k".to_string(),
        },
    );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::QuotientApproximation(wrong),
            &semantics,
            &budget
        ),
        Err(NormalFormRefusal::PseudoMersenneDeltaOutOfRange { .. })
    ));

    // Powers of two have no pseudo-Mersenne representation.
    assert!(matches!(
        derive_pseudo_mersenne(&pow2(8), &budget),
        Err(NormalFormRefusal::PseudoMersenneNotRepresentable { .. })
    ));

    // Tight relation budget refuses a four-relation decomposition.
    let tight = NormalFormBudget {
        max_relations_per_form: 2,
        ..NormalFormBudget::default()
    };
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::QuotientApproximation(form),
            &semantics,
            &tight
        ),
        Err(NormalFormRefusal::StepBudgetExceeded { .. })
    ));
}

// ---------------------------------------------------------------------------
// 3. Residual bounds
// ---------------------------------------------------------------------------

#[test]
fn residual_bounds_certify_and_fail_closed() {
    let budget = NormalFormBudget::default();
    let upper = int(501);
    let semantics = MachineSemantics::new(vec![lf(&[("r", rat(1)), ("t", rat(1))], upper.neg())])
        .with_nonnegativity(nonneg("r", "synthetic residual lower witness"))
        .with_nonnegativity(nonneg("t", "synthetic residual upper complement"));
    let form = ResidualBound::new("r", zero(), upper.clone(), CorrectionClass::subtract_one());
    let certified = certify_normal_form(
        &ArithmeticNormalForm::ResidualBound(form.clone()),
        &semantics,
        &budget,
    )
    .expect("residual bound certifies");
    match certified {
        CertifiedNormalForm::ResidualBound(cert) => {
            assert_eq!(cert.form, form);
            assert!(cert.equality.is_none());
            assert_eq!(cert.lower_witness_atom.as_deref(), Some("r"));
            assert_eq!(cert.upper_witness_atom.as_deref(), Some("t"));
            assert!(cert.lower_relation.is_none());
            let (relation, evidence) = cert.upper_relation.as_ref().expect("upper relation");
            assert_eq!(*relation, lf(&[("r", rat(1)), ("t", rat(1))], upper.neg()));
            assert!(matches!(
                evidence,
                VerificationEvidence::ExactLinearSpan { .. }
            ));
            assert_eq!(cert.lower_witness.as_ref().unwrap().atom, "r");
            assert_eq!(cert.upper_witness.as_ref().unwrap().atom, "t");
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }

    // Equality bound certifies through one exact relation and needs no witness.
    let pinned = MachineSemantics::new(vec![small(&[("r", 1)], -5)]);
    let equality = ResidualBound::new("r", int(5), int(5), CorrectionClass::none());
    match certify_normal_form(
        &ArithmeticNormalForm::ResidualBound(equality.clone()),
        &pinned,
        &budget,
    )
    .expect("equality bound certifies")
    {
        CertifiedNormalForm::ResidualBound(cert) => {
            let (relation, evidence) = cert.equality.expect("equality relation");
            assert_eq!(relation, small(&[("r", 1)], -5));
            assert!(matches!(
                evidence,
                VerificationEvidence::ExactLinearSpan { .. }
            ));
            assert!(cert.lower_relation.is_none());
            assert!(cert.upper_relation.is_none());
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }

    // Invalid order.
    let invalid = ResidualBound::new("r", int(5), int(4), CorrectionClass::none());
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ResidualBound(invalid),
            &semantics,
            &budget
        ),
        Err(NormalFormRefusal::BoundOrderInvalid { .. })
    ));

    // Missing upper witness.
    let lower_only = MachineSemantics::new(vec![]).with_nonnegativity(nonneg("r", "only lower"));
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ResidualBound(form.clone()),
            &lower_only,
            &budget
        ),
        Err(NormalFormRefusal::MissingBoundWitness { role: "upper", .. })
    ));

    // Negative nonnegativity witness lower endpoint fails closed.
    let negative_witness =
        MachineSemantics::new(vec![lf(&[("r", rat(1)), ("t", rat(1))], upper.neg())])
            .with_nonnegativity(nonneg("r", "ok"))
            .with_nonnegativity(
                SuppliedNonnegativityWitness::new("t", "negative lower").with_lower(rat(-1)),
            );
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ResidualBound(form),
            &negative_witness,
            &budget
        ),
        Err(NormalFormRefusal::MissingNonnegativityWitness { atom, .. }) if atom == "t"
    ));

    // False equality relation derives a contradiction.
    let zero_fact = MachineSemantics::new(vec![small(&[("r", 1)], 0)]);
    let false_equality = ResidualBound::new("r", int(1), int(1), CorrectionClass::none());
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ResidualBound(false_equality),
            &zero_fact,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::FalseUnderFacts { .. },
            ..
        })
    ));
}

// ---------------------------------------------------------------------------
// 4. Modular congruence
// ---------------------------------------------------------------------------

#[test]
fn modular_congruence_forms_certify_and_fail_closed() {
    let budget = NormalFormBudget::default();
    let fact = small(&[("x", 1), ("y", -1), ("q", -11)], 0);
    let semantics = MachineSemantics::new(vec![fact.clone()]);
    let form =
        ModularCongruenceForm::new("x", "y", CongruenceModulus::Exact { modulus: int(11) }, "q");
    let certified = certify_normal_form(
        &ArithmeticNormalForm::ModularCongruence(form),
        &semantics,
        &budget,
    )
    .expect("exact congruence certifies");
    match certified {
        CertifiedNormalForm::ModularCongruence(cert) => {
            assert_eq!(cert.modulus, int(11));
            assert_eq!(cert.relation, fact);
            assert!(matches!(
                cert.evidence,
                VerificationEvidence::ExactLinearSpan { .. }
            ));
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }

    // Word modulus 2^64.
    let base = pow2(64);
    let word_fact = lf(
        &[
            ("x", rat(1)),
            ("y", rat(-1)),
            ("q", ratio_exact(&base).neg()),
        ],
        zero(),
    );
    let word_semantics = MachineSemantics::new(vec![word_fact.clone()]);
    let word_form =
        ModularCongruenceForm::new("x", "y", CongruenceModulus::Word { width_bits: 64 }, "q");
    match certify_normal_form(
        &ArithmeticNormalForm::ModularCongruence(word_form),
        &word_semantics,
        &budget,
    )
    .expect("word congruence certifies")
    {
        CertifiedNormalForm::ModularCongruence(cert) => {
            assert_eq!(cert.modulus, base);
            assert_eq!(cert.relation, word_fact);
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }

    // Zero modulus refused.
    let zero_modulus =
        ModularCongruenceForm::new("x", "y", CongruenceModulus::Exact { modulus: zero() }, "q");
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ModularCongruence(zero_modulus),
            &semantics,
            &budget
        ),
        Err(NormalFormRefusal::ModulusNotPositive { .. })
    ));

    // Missing quotient relation refused.
    let partial = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1)], 0)]);
    let form =
        ModularCongruenceForm::new("x", "y", CongruenceModulus::Exact { modulus: int(11) }, "q");
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ModularCongruence(form),
            &partial,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        })
    ));

    // Contradictory facts give an exact refutation.
    let pinned = MachineSemantics::new(vec![
        small(&[("x", 1)], 0),
        small(&[("y", 1)], -1),
        small(&[("q", 1)], 0),
    ]);
    let form =
        ModularCongruenceForm::new("x", "y", CongruenceModulus::Exact { modulus: int(11) }, "q");
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ModularCongruence(form),
            &pinned,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::FalseUnderFacts { .. },
            ..
        })
    ));
}

// ---------------------------------------------------------------------------
// 5. Conditional correction
// ---------------------------------------------------------------------------

#[test]
fn conditional_correction_certifies_guard_bound_and_mask_binding() {
    let budget = NormalFormBudget::default();
    let p = int(251);
    let subtract_semantics = MachineSemantics::new(vec![
        lf(
            &[("raw", rat(1)), ("corrected", rat(-1)), ("c", rat(-251))],
            zero(),
        ),
        small(&[("c", 1), ("cbar", 1)], -1),
    ])
    .with_nonnegativity(nonneg("c", "guard carry witness"))
    .with_nonnegativity(nonneg("cbar", "guard complement witness"));
    let form = ConditionalCorrectionForm {
        width_bits: 16,
        raw: "raw".to_string(),
        corrected: "corrected".to_string(),
        modulus: p.clone(),
        correction: "c".to_string(),
        correction_bound: ResidualBound::new("c", zero(), one(), CorrectionClass::none()),
        direction: CorrectionDirection::Subtract,
        class: CorrectionClass::subtract_one(),
        mask: None,
    };
    let certified = certify_normal_form(
        &ArithmeticNormalForm::ConditionalCorrection(form.clone()),
        &subtract_semantics,
        &budget,
    )
    .expect("subtract correction certifies");
    match certified {
        CertifiedNormalForm::ConditionalCorrection(cert) => {
            assert_eq!(cert.form, form);
            assert_eq!(cert.bound.lower_witness_atom.as_deref(), Some("c"));
            assert_eq!(cert.bound.upper_witness_atom.as_deref(), Some("cbar"));
            assert_eq!(cert.bound.form.upper, one());
            assert!(matches!(
                cert.relation_evidence,
                VerificationEvidence::ExactLinearSpan { .. }
            ));
            assert!(cert.mask.is_none());
            assert!(cert.mask_carry_relation.is_none());
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }

    // Additive orientation: corrected = raw + modulus * c.
    let add_semantics = MachineSemantics::new(vec![
        lf(
            &[("corrected", rat(1)), ("raw", rat(-1)), ("c", rat(-251))],
            zero(),
        ),
        small(&[("c", 1), ("cbar", 1)], -1),
    ])
    .with_nonnegativity(nonneg("c", "guard carry witness"))
    .with_nonnegativity(nonneg("cbar", "guard complement witness"));
    let add_form = ConditionalCorrectionForm {
        width_bits: 16,
        raw: "raw".to_string(),
        corrected: "corrected".to_string(),
        modulus: p.clone(),
        correction: "c".to_string(),
        correction_bound: ResidualBound::new("c", zero(), one(), CorrectionClass::none()),
        direction: CorrectionDirection::Add,
        class: CorrectionClass::add_one(),
        mask: None,
    };
    certify_normal_form(
        &ArithmeticNormalForm::ConditionalCorrection(add_form),
        &add_semantics,
        &budget,
    )
    .expect("add correction certifies");

    // Mask/guard selection: correction carry `c` bound to mask carry `mcarry`
    // by an exact fact.
    let mask_semantics = MachineSemantics::new(vec![
        lf(
            &[("raw", rat(1)), ("corrected", rat(-1)), ("c", rat(-251))],
            zero(),
        ),
        small(&[("c", 1), ("cbar", 1)], -1),
        lf(&[("c", rat(1)), ("mcarry", rat(-1))], zero()),
        lf(
            &[("w", rat(1)), ("mcarry", ratio_exact(&int(255)).neg())],
            zero(),
        ),
        lf(&[("a", rat(1)), ("mcarry", rat(-17))], zero()),
    ])
    .with_nonnegativity(nonneg("c", "guard carry witness"))
    .with_nonnegativity(nonneg("cbar", "guard complement witness"));
    let mask = MaskMeaning::new(
        8,
        "w",
        "mcarry",
        MaskPolarity::Direct,
        vec![MaskAndRow {
            constant: int(17),
            atom: "a".to_string(),
        }],
    );
    let mask_form = ConditionalCorrectionForm {
        width_bits: 16,
        raw: "raw".to_string(),
        corrected: "corrected".to_string(),
        modulus: p,
        correction: "c".to_string(),
        correction_bound: ResidualBound::new("c", zero(), one(), CorrectionClass::none()),
        direction: CorrectionDirection::Subtract,
        class: CorrectionClass::conditional_select_one(),
        mask: Some(mask.clone()),
    };
    match certify_normal_form(
        &ArithmeticNormalForm::ConditionalCorrection(mask_form),
        &mask_semantics,
        &budget,
    )
    .expect("guarded mask correction certifies")
    {
        CertifiedNormalForm::ConditionalCorrection(cert) => {
            let certified_mask = cert.mask.expect("mask certificate recorded");
            assert_eq!(certified_mask.meaning, mask);
            let (binding, evidence) = cert
                .mask_carry_relation
                .expect("mask carry binding certified");
            assert_eq!(binding, lf(&[("c", rat(1)), ("mcarry", rat(-1))], zero()));
            assert!(matches!(
                evidence,
                VerificationEvidence::ExactLinearSpan { .. }
            ));
        }
        other => panic!("unexpected certified kind {}", other.kind()),
    }

    // Class/direction mismatch fails closed.
    let mismatch = ConditionalCorrectionForm {
        width_bits: 16,
        raw: "raw".to_string(),
        corrected: "corrected".to_string(),
        modulus: int(251),
        correction: "c".to_string(),
        correction_bound: ResidualBound::new("c", zero(), one(), CorrectionClass::none()),
        direction: CorrectionDirection::Subtract,
        class: CorrectionClass::add_one(),
        mask: None,
    };
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ConditionalCorrection(mismatch),
            &subtract_semantics,
            &budget
        ),
        Err(NormalFormRefusal::CorrectionClassMismatch { .. })
    ));

    // Class/bound mismatch fails closed.
    let wrong_bound = ConditionalCorrectionForm {
        width_bits: 16,
        raw: "raw".to_string(),
        corrected: "corrected".to_string(),
        modulus: int(251),
        correction: "c".to_string(),
        correction_bound: ResidualBound::new("c", zero(), int(2), CorrectionClass::none()),
        direction: CorrectionDirection::Subtract,
        class: CorrectionClass::subtract_one(),
        mask: None,
    };
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ConditionalCorrection(wrong_bound),
            &subtract_semantics,
            &budget
        ),
        Err(NormalFormRefusal::CorrectionClassMismatch { .. })
    ));

    // Mask whose carry is not bound to the correction atom fails closed.
    let unlinked_mask_semantics = MachineSemantics::new(vec![
        lf(
            &[("raw", rat(1)), ("corrected", rat(-1)), ("c", rat(-251))],
            zero(),
        ),
        small(&[("c", 1), ("cbar", 1)], -1),
        lf(
            &[("w", rat(1)), ("mcarry", ratio_exact(&int(255)).neg())],
            zero(),
        ),
        lf(&[("a", rat(1)), ("mcarry", rat(-17))], zero()),
    ])
    .with_nonnegativity(nonneg("c", "guard carry witness"))
    .with_nonnegativity(nonneg("cbar", "guard complement witness"));
    let unlinked_mask = MaskMeaning::new(
        8,
        "w",
        "mcarry",
        MaskPolarity::Direct,
        vec![MaskAndRow {
            constant: int(17),
            atom: "a".to_string(),
        }],
    );
    let unlinked_form = ConditionalCorrectionForm {
        width_bits: 16,
        raw: "raw".to_string(),
        corrected: "corrected".to_string(),
        modulus: int(251),
        correction: "c".to_string(),
        correction_bound: ResidualBound::new("c", zero(), one(), CorrectionClass::none()),
        direction: CorrectionDirection::Subtract,
        class: CorrectionClass::conditional_select_one(),
        mask: Some(unlinked_mask),
    };
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ConditionalCorrection(unlinked_form),
            &unlinked_mask_semantics,
            &budget
        ),
        Err(NormalFormRefusal::MaskCarryMismatch { .. })
    ));

    // Contradictory correction relation is an exact refutation.
    let false_semantics = MachineSemantics::new(vec![
        small(&[("raw", 1), ("corrected", -1)], 0),
        small(&[("c", 1)], -1),
        small(&[("c", 1), ("cbar", 1)], -1),
    ])
    .with_nonnegativity(nonneg("c", "guard carry witness"))
    .with_nonnegativity(nonneg("cbar", "guard complement witness"));
    let false_form = ConditionalCorrectionForm {
        width_bits: 16,
        raw: "raw".to_string(),
        corrected: "corrected".to_string(),
        modulus: int(251),
        correction: "c".to_string(),
        correction_bound: ResidualBound::new("c", zero(), one(), CorrectionClass::none()),
        direction: CorrectionDirection::Subtract,
        class: CorrectionClass::subtract_one(),
        mask: None,
    };
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ConditionalCorrection(false_form),
            &false_semantics,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::FalseUnderFacts { .. },
            ..
        })
    ));
}

// ---------------------------------------------------------------------------
// 6. Family front ends
// ---------------------------------------------------------------------------

fn montgomery_fixture(
    bits: u32,
    modulus: i64,
) -> (
    tekmerion::tools::arith_derive::MontConstruction,
    MachineSemantics,
    ExactInt,
) {
    let p = int(modulus);
    let width = ScalarWidth::new(bits).expect("valid scalar width");
    let roles = tekmerion::tools::arith_derive::MontCoreRoles::new(
        width,
        MontReductionRoles::new(
            tekmerion::tools::arith_derive::Quantity::value("dividend"),
            BasePoly::modulus(),
            tekmerion::tools::arith_derive::Quantity::value("quotient"),
            tekmerion::tools::arith_derive::Quantity::value("residual"),
        ),
    )
    .with_product(MontProductRoles::new(
        tekmerion::tools::arith_derive::Quantity::value("left"),
        Some(tekmerion::tools::arith_derive::Quantity::value("right")),
        Some(tekmerion::tools::arith_derive::Quantity::value("addend")),
        Some(tekmerion::tools::arith_derive::Quantity::value("carry_in")),
        tekmerion::tools::arith_derive::Quantity::value("result"),
        tekmerion::tools::arith_derive::Quantity::value("carry_out"),
    ))
    .with_correction(MontCorrectionRoles::new(
        tekmerion::tools::arith_derive::Quantity::value("residual"),
        tekmerion::tools::arith_derive::Quantity::value("corrected"),
        tekmerion::tools::arith_derive::Quantity::value("modulus_atom"),
        tekmerion::tools::arith_derive::Quantity::value("correction_count"),
    ));
    let construction = MontConstructionCore::build(
        MontOperation::MontMul,
        MontOperation::MontMul.preset_contract(),
        &roles,
    )
    .expect("MontConstructionCore builds");
    let upper = p.mul(&int(2)).sub(&one());
    let semantics = MachineSemantics::new(vec![
        lf(
            &[
                ("dividend", rat(1)),
                ("quotient", ratio_exact(&p).neg()),
                ("residual", rat(-1)),
            ],
            zero(),
        ),
        lf(
            &[("residual", rat(1)), ("residual_complement", rat(1))],
            upper.neg(),
        ),
        lf(
            &[
                ("residual", rat(1)),
                ("corrected", rat(-1)),
                ("correction_count", ratio_exact(&p).neg()),
            ],
            zero(),
        ),
        lf(
            &[("correction_count", rat(1)), ("count_complement", rat(1))],
            int(-1),
        ),
    ])
    .with_nonnegativity(nonneg("residual", "montgomery residual witness"))
    .with_nonnegativity(nonneg(
        "residual_complement",
        "montgomery residual complement witness",
    ))
    .with_nonnegativity(nonneg("correction_count", "montgomery guard witness"))
    .with_nonnegativity(nonneg(
        "count_complement",
        "montgomery guard complement witness",
    ));
    (construction, semantics, p)
}

#[test]
fn montgomery_front_end_recovers_all_shared_forms() {
    let (construction, semantics, p) = montgomery_fixture(64, 17);
    let budget = NormalFormBudget::default();
    let recovered = construction
        .recover_shared_normal_forms(&semantics, &p, None, &budget)
        .expect("Montgomery shared normal forms recover");
    assert_eq!(recovered.family, ArithmeticFamily::Montgomery);
    let quotient = recovered.quotient.as_ref().expect("quotient form");
    assert_eq!(
        quotient.form,
        QuotientApproximation::new(
            64,
            "dividend",
            "quotient",
            p.clone(),
            "residual",
            QuotientDecomposition::None
        )
    );
    let bound = recovered.residual_bound.as_ref().expect("residual bound");
    assert_eq!(
        bound.form,
        ResidualBound::new("residual", zero(), int(33), CorrectionClass::subtract_one())
    );
    assert_eq!(bound.lower_witness_atom.as_deref(), Some("residual"));
    assert_eq!(
        bound.upper_witness_atom.as_deref(),
        Some("residual_complement")
    );
    let congruence = recovered.congruence.as_ref().expect("congruence");
    assert_eq!(
        congruence.form,
        ModularCongruenceForm::new(
            "dividend",
            "residual",
            CongruenceModulus::Exact { modulus: p.clone() },
            "quotient"
        )
    );
    let correction = recovered
        .conditional_correction
        .as_ref()
        .expect("conditional correction");
    assert_eq!(correction.form.raw, "residual");
    assert_eq!(correction.form.corrected, "corrected");
    assert_eq!(correction.form.modulus, p);
    assert_eq!(correction.form.correction, "correction_count");
    assert_eq!(correction.form.direction, CorrectionDirection::Subtract);
    assert_eq!(correction.form.class, CorrectionClass::subtract_one());
    assert_eq!(correction.form.correction_bound.lower, zero());
    assert_eq!(correction.form.correction_bound.upper, one());
    assert!(correction.form.mask.is_none());

    let kinds: Vec<&str> = recovered.forms().iter().map(|form| form.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            "quotient_approximation",
            "residual_bound",
            "modular_congruence",
            "conditional_correction"
        ]
    );
    for form in recovered.forms() {
        let certified = certify_normal_form(&form, &semantics, &budget)
            .expect("one core verifier re-certifies each recovered form");
        assert_eq!(certified.form(), form);
    }

    // A contract without correction recovers the first three forms only.
    let p17 = int(17);
    let contract = tekmerion::tools::arith_derive::MontOutputContract::new(
        tekmerion::tools::arith_derive::MontGuard::Guarded,
        tekmerion::tools::arith_derive::MontEqualityForm::Canonical,
        tekmerion::tools::arith_derive::MontBounds::new(true, None, true),
        MontCorrection::None,
    );
    let roles = tekmerion::tools::arith_derive::MontCoreRoles::new(
        ScalarWidth::new(64).unwrap(),
        MontReductionRoles::new(
            tekmerion::tools::arith_derive::Quantity::value("dividend"),
            BasePoly::modulus(),
            tekmerion::tools::arith_derive::Quantity::value("quotient"),
            tekmerion::tools::arith_derive::Quantity::value("residual"),
        ),
    )
    .with_product(MontProductRoles::new(
        tekmerion::tools::arith_derive::Quantity::value("left"),
        Some(tekmerion::tools::arith_derive::Quantity::value("right")),
        None,
        None,
        tekmerion::tools::arith_derive::Quantity::value("result"),
        tekmerion::tools::arith_derive::Quantity::value("carry_out"),
    ));
    let construction_no_correction =
        MontConstructionCore::build(MontOperation::MontMul, contract, &roles).unwrap();
    let p = p17;
    let semantics = MachineSemantics::new(vec![
        lf(
            &[
                ("dividend", rat(1)),
                ("quotient", ratio_exact(&p).neg()),
                ("residual", rat(-1)),
            ],
            zero(),
        ),
        lf(
            &[("residual", rat(1)), ("residual_complement", rat(1))],
            p.sub(&one()).neg(),
        ),
    ])
    .with_nonnegativity(nonneg("residual", "residual witness"))
    .with_nonnegativity(nonneg("residual_complement", "complement witness"));
    let recovered = construction_no_correction
        .recover_shared_normal_forms(&semantics, &p, None, &budget)
        .expect("no-correction Montgomery forms recover");
    assert!(recovered.conditional_correction.is_none());
    assert!(recovered.quotient.is_some());
    assert!(recovered.residual_bound.is_some());
    assert!(recovered.congruence.is_some());
}

fn cmul_fixture() -> (
    CmulFrontEndInput,
    ExactInt,
    MachineSemantics,
    ExactInt,
    ExactInt,
    ExactInt,
) {
    let p = pow2(64).sub(&int(59));
    let radix = pow2(64);
    let delta = int(59);
    let upper = p.mul(&int(2)).sub(&one());
    let bits = 64u32;
    let base = pow2(bits);
    let bm1 = base.sub(&one());
    let k_mask = ExactInt::from_u128(0xffff_ffff);
    let semantics = MachineSemantics::new(vec![
        lf(
            &[
                ("N", rat(1)),
                ("h", ratio_exact(&radix).neg()),
                ("l", rat(-1)),
            ],
            zero(),
        ),
        small(&[("q", 1), ("h", -1), ("k", -1)], 0),
        lf(
            &[
                ("R", rat(1)),
                ("l", rat(-1)),
                ("h", ratio_exact(&delta).neg()),
                ("k", ratio_exact(&p)),
            ],
            zero(),
        ),
        lf(
            &[("N", rat(1)), ("q", ratio_exact(&p).neg()), ("R", rat(-1))],
            zero(),
        ),
        lf(&[("R", rat(1)), ("R_comp", rat(1))], upper.neg()),
        lf(
            &[("R", rat(1)), ("W", rat(-1)), ("c", ratio_exact(&p).neg())],
            zero(),
        ),
        small(&[("c", 1), ("cbar", 1)], -1),
        lf(&[("w", rat(1)), ("c", ratio_exact(&bm1).neg())], zero()),
        lf(&[("aK", rat(1)), ("c", ratio_exact(&k_mask).neg())], zero()),
    ])
    .with_nonnegativity(nonneg("R", "cmul residual witness"))
    .with_nonnegativity(nonneg("R_comp", "cmul residual complement witness"))
    .with_nonnegativity(nonneg("c", "cmul guard witness"))
    .with_nonnegativity(nonneg("cbar", "cmul guard complement witness"));
    let input = CmulFrontEndInput {
        width_bits: bits,
        dividend: "N".to_string(),
        high: "h".to_string(),
        low: "l".to_string(),
        quotient: "q".to_string(),
        quotient_adjustment: "k".to_string(),
        residual: "R".to_string(),
        corrected_residual: Some("W".to_string()),
        residual_guard: Some("c".to_string()),
        correction: Some(CorrectionClass::subtract_one()),
        direction: Some(CorrectionDirection::Subtract),
        mask: Some(MaskMeaning::new(
            bits,
            "w",
            "c",
            MaskPolarity::Direct,
            vec![MaskAndRow {
                constant: k_mask.clone(),
                atom: "aK".to_string(),
            }],
        )),
    };
    (input, p, semantics, upper, delta, k_mask)
}

#[test]
fn cmul_front_end_recovers_pseudo_mersenne_and_mask_guarded_forms() {
    let (input, p, semantics, upper, delta, k_mask) = cmul_fixture();
    let budget = NormalFormBudget::default();
    let recovered = recover_cmul_normal_forms(&input, &p, &semantics, &budget)
        .expect("CMUL shared normal forms recover");
    assert_eq!(recovered.family, ArithmeticFamily::Cmul);
    let quotient = recovered.quotient.as_ref().expect("quotient form");
    match &quotient.form.decomposition {
        QuotientDecomposition::RadixPseudoMersenne {
            radix_bits,
            radix,
            delta: form_delta,
            high,
            low,
            adjustment,
        } => {
            assert_eq!(radix_bits, &64);
            assert_eq!(radix, &pow2(64));
            assert_eq!(form_delta, &delta);
            assert_eq!(high, "h");
            assert_eq!(low, "l");
            assert_eq!(adjustment, "k");
        }
        other => panic!("expected pseudo-Mersenne decomposition, got {other:?}"),
    }
    assert_eq!(quotient.relations.len(), 4);
    assert_eq!(quotient.form.modulus, p);

    let bound = recovered.residual_bound.as_ref().expect("residual bound");
    assert_eq!(bound.form.residual, "R");
    assert_eq!(bound.form.lower, zero());
    assert_eq!(bound.form.upper, upper);
    assert_eq!(bound.form.correction, CorrectionClass::subtract_one());

    let congruence = recovered.congruence.as_ref().expect("congruence");
    assert_eq!(congruence.form.lhs, "N");
    assert_eq!(congruence.form.rhs, "R");
    assert_eq!(congruence.form.quotient, "q");
    assert_eq!(
        congruence.form.modulus,
        CongruenceModulus::Exact { modulus: p.clone() }
    );

    let correction = recovered
        .conditional_correction
        .as_ref()
        .expect("conditional correction");
    assert_eq!(correction.form.raw, "R");
    assert_eq!(correction.form.corrected, "W");
    assert_eq!(correction.form.correction, "c");
    assert_eq!(correction.form.direction, CorrectionDirection::Subtract);
    assert_eq!(correction.form.class, CorrectionClass::subtract_one());
    let certified_mask = correction.mask.as_ref().expect("mask certified");
    assert_eq!(certified_mask.meaning.word_atom, "w");
    assert_eq!(certified_mask.meaning.carry_atom, "c");
    assert_eq!(certified_mask.meaning.and_rows.len(), 1);
    assert_eq!(certified_mask.meaning.and_rows[0].constant, k_mask);
    assert!(correction.mask_carry_relation.is_some());

    for form in recovered.forms() {
        let certified = certify_normal_form(&form, &semantics, &budget)
            .expect("the one core verifier re-certifies each CMUL form");
        assert_eq!(certified.form(), form);
    }

    // Power-of-two modulus is not pseudo-Mersenne.
    assert!(matches!(
        recover_cmul_normal_forms(&input, &pow2(64), &semantics, &budget),
        Err(NormalFormRefusal::PseudoMersenneNotRepresentable { .. })
    ));

    // Missing required correction role fails closed.
    let mut missing_role = input.clone();
    missing_role.corrected_residual = None;
    assert!(matches!(
        recover_cmul_normal_forms(&missing_role, &p, &semantics, &budget),
        Err(NormalFormRefusal::MissingNormalForm {
            family: "cmul",
            kind: "conditional_correction",
            ..
        })
    ));

    // Missing quotient identity fact fails closed.
    let partial = MachineSemantics::new(vec![
        lf(
            &[
                ("N", rat(1)),
                ("h", ratio_exact(&pow2(64)).neg()),
                ("l", rat(-1)),
            ],
            zero(),
        ),
        small(&[("q", 1), ("h", -1), ("k", -1)], 0),
    ]);
    assert!(matches!(
        recover_cmul_normal_forms(&input, &p, &partial, &budget),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        })
    ));
}

#[test]
fn modular_reduction_front_end_recovers_forms_from_barrett() {
    let budget = NormalFormBudget::default();
    let certificate =
        BarrettCertificate::derive(&int(64), 1, &int(17), &int(2703)).expect("Barrett cert");
    let recovered = recover_modular_reduction_forms_from_barrett(&certificate, &budget)
        .expect("Barrett shared normal forms recover");
    assert_eq!(recovered.family, ArithmeticFamily::ModularReduction);

    let quotient = recovered.quotient.as_ref().expect("quotient form");
    assert_eq!(
        quotient.form,
        QuotientApproximation::new(
            5,
            "dividend",
            "quotient",
            int(17),
            "residual",
            QuotientDecomposition::None
        )
    );
    let bound = recovered.residual_bound.as_ref().expect("residual bound");
    assert_eq!(bound.form.residual, "residual");
    assert_eq!(bound.form.lower, zero());
    assert_eq!(bound.form.upper, int(33));
    assert_eq!(bound.form.correction, CorrectionClass::subtract_one());
    let congruence = recovered.congruence.as_ref().expect("congruence");
    assert_eq!(
        congruence.form,
        ModularCongruenceForm::new(
            "dividend",
            "residual",
            CongruenceModulus::Exact { modulus: int(17) },
            "quotient"
        )
    );
    let correction = recovered
        .conditional_correction
        .as_ref()
        .expect("conditional correction");
    assert_eq!(correction.form.raw, "residual");
    assert_eq!(correction.form.corrected, "corrected");
    assert_eq!(correction.form.modulus, int(17));
    assert_eq!(correction.form.correction, "correction_count");
    assert_eq!(correction.form.direction, CorrectionDirection::Subtract);
    assert_eq!(correction.form.class, CorrectionClass::subtract_one());
    assert_eq!(correction.form.correction_bound.lower, zero());
    assert_eq!(correction.form.correction_bound.upper, one());

    // Tampered certificate fails its own check before any lifting.
    let mut tampered = certificate.clone();
    tampered.q_hat = tampered.q_hat.add(&one());
    assert!(matches!(
        recover_modular_reduction_forms_from_barrett(&tampered, &budget),
        Err(NormalFormRefusal::SourceCertificateRefused {
            source: "barrett_reduction",
            ..
        })
    ));
}

// ---------------------------------------------------------------------------
// 7. Transfer / deduplication with one core verifier
// ---------------------------------------------------------------------------

#[test]
fn shared_forms_are_identical_across_two_families_and_cross_certified() {
    let budget = NormalFormBudget::default();
    let (construction, montgomery_semantics, p) = montgomery_fixture(5, 17);
    let montgomery = construction
        .recover_shared_normal_forms(&montgomery_semantics, &p, None, &budget)
        .expect("Montgomery forms recover");
    let certificate =
        BarrettCertificate::derive(&int(64), 1, &p, &int(2703)).expect("Barrett cert");
    let barrett = recover_modular_reduction_forms_from_barrett(&certificate, &budget)
        .expect("Barrett forms recover");
    let (barrett_semantics, lifted_modulus, width_bits, _) =
        lift_barrett_semantics(&certificate, &budget).expect("lift Barrett semantics");
    assert_eq!(lifted_modulus, p);
    assert_eq!(width_bits, 5);

    // Two distinct families recover literally the same shared representation.
    assert_eq!(
        montgomery.quotient.as_ref().unwrap().form,
        barrett.quotient.as_ref().unwrap().form
    );
    assert_eq!(
        montgomery.residual_bound.as_ref().unwrap().form,
        barrett.residual_bound.as_ref().unwrap().form
    );
    assert_eq!(
        montgomery.congruence.as_ref().unwrap().form,
        barrett.congruence.as_ref().unwrap().form
    );
    assert_eq!(
        montgomery.conditional_correction.as_ref().unwrap().form,
        barrett.conditional_correction.as_ref().unwrap().form
    );
    assert_eq!(montgomery.forms(), barrett.forms());

    // One core verifier certifies the Montgomery forms against the Barrett
    // lifted semantics and the Barrett forms against the Montgomery semantics.
    for form in montgomery.forms() {
        let certified = certify_normal_form(&form, &barrett_semantics, &budget)
            .expect("core verifier certifies Montgomery form under Barrett semantics");
        assert_eq!(certified.form(), form);
    }
    for form in barrett.forms() {
        let certified = certify_normal_form(&form, &montgomery_semantics, &budget)
            .expect("core verifier certifies Barrett form under Montgomery semantics");
        assert_eq!(certified.form(), form);
    }
}

// ---------------------------------------------------------------------------
// 8. Determinism, reconstruction and budgets
// ---------------------------------------------------------------------------

#[test]
fn reconstruction_determinism_and_budgets_are_bounded() {
    let budget = NormalFormBudget::default();
    let (semantics, meaning, _, _, _) = direct_mask_fixture();
    let first = semantics
        .certify_mask_meaning(&meaning, &budget)
        .expect("first certification");
    let second = semantics
        .certify_mask_meaning(&meaning, &budget)
        .expect("second certification");
    assert_eq!(first, second);

    let (construction, montgomery_semantics, p) = montgomery_fixture(64, 17);
    let first = construction
        .recover_shared_normal_forms(&montgomery_semantics, &p, None, &budget)
        .unwrap();
    let second = construction
        .recover_shared_normal_forms(&montgomery_semantics, &p, None, &budget)
        .unwrap();
    assert_eq!(first, second);

    let certificate =
        BarrettCertificate::derive(&int(64), 1, &int(17), &int(2703)).expect("Barrett cert");
    let first = recover_modular_reduction_forms_from_barrett(&certificate, &budget).unwrap();
    let second = recover_modular_reduction_forms_from_barrett(&certificate, &budget).unwrap();
    assert_eq!(first, second);

    // Deterministic relation reconstruction from normal-form fields.
    let (pseudo_semantics, pseudo_form) = pseudo_mersenne_quotient_fixture();
    let relations = ArithmeticNormalForm::QuotientApproximation(pseudo_form.clone())
        .relations()
        .expect("relations reconstruct");
    assert_eq!(relations.len(), 4);
    let explicit_bound = ResidualBound::new("r", zero(), int(501), CorrectionClass::subtract_one())
        .with_lower_witness("r")
        .with_upper_witness("t");
    let bound_relations = ArithmeticNormalForm::ResidualBound(explicit_bound)
        .relations()
        .expect("bound relations reconstruct");
    assert_eq!(
        bound_relations,
        vec![lf(&[("r", rat(1)), ("t", rat(1))], int(-501))]
    );
    let (input, p, cmul_semantics, _, _, _) = cmul_fixture();
    let recovered = recover_cmul_normal_forms(&input, &p, &cmul_semantics, &budget).unwrap();
    let correction_form = recovered.conditional_correction.unwrap().form;
    let correction_relations = ArithmeticNormalForm::ConditionalCorrection(correction_form)
        .relations()
        .expect("conditional correction relations reconstruct");
    assert_eq!(correction_relations.len(), 2);

    // Budgets: width ceiling, relation ceiling, atom ceiling.
    let invalid = NormalFormBudget {
        max_width_bits: 0,
        ..NormalFormBudget::default()
    };
    assert!(matches!(
        semantics.certify_mask_meaning(&meaning, &invalid),
        Err(NormalFormRefusal::InvalidBudget { .. })
    ));
    let above_ceiling = NormalFormBudget {
        max_width_bits: 8192,
        ..NormalFormBudget::default()
    };
    assert!(matches!(
        semantics.certify_mask_meaning(&meaning, &above_ceiling),
        Err(NormalFormRefusal::InvalidBudget { .. })
    ));
    let narrow = NormalFormBudget {
        max_width_bits: 32,
        ..NormalFormBudget::default()
    };
    assert!(matches!(
        semantics.certify_mask_meaning(&meaning, &narrow),
        Err(NormalFormRefusal::WidthOutOfRange { .. })
    ));
    let few_relations = NormalFormBudget {
        max_relations_per_form: 2,
        ..NormalFormBudget::default()
    };
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::QuotientApproximation(pseudo_form),
            &pseudo_semantics,
            &few_relations
        ),
        Err(NormalFormRefusal::StepBudgetExceeded { .. })
    ));
    let few_atoms = NormalFormBudget {
        max_atoms: 1,
        ..NormalFormBudget::default()
    };
    let simple_semantics =
        MachineSemantics::new(vec![small(&[("N", 1), ("q", -11), ("r", -1)], 0)]);
    let simple_form =
        QuotientApproximation::new(8, "N", "q", int(11), "r", QuotientDecomposition::None);
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::QuotientApproximation(simple_form),
            &simple_semantics,
            &few_atoms
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::Budget(_),
            ..
        })
    ));
}

// ---------------------------------------------------------------------------
// 9. Simulation outside trust
// ---------------------------------------------------------------------------

#[test]
fn concrete_pointwise_models_never_certify_without_semantics() {
    let budget = NormalFormBudget::default();
    let empty = MachineSemantics::new(vec![]);

    // 81 = 7*11 + 4 is a concrete instance of the quotient identity, but an
    // empty fact set entails nothing.
    assert_eq!(int(7).mul(&int(11)).add(&int(4)), int(81));
    let quotient =
        QuotientApproximation::new(8, "N", "q", int(11), "r", QuotientDecomposition::None);
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::QuotientApproximation(quotient),
            &empty,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        })
    ));

    // w = 0, c = 0 satisfies w = (2^4 - 1)*c pointwise, but is not entailed.
    let mask = MaskMeaning::new(
        4,
        "w",
        "c",
        MaskPolarity::Direct,
        vec![MaskAndRow {
            constant: int(3),
            atom: "a".to_string(),
        }],
    );
    assert!(matches!(
        empty.certify_mask_meaning(&mask, &budget),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        })
    ));

    // r = 0 satisfies 0 <= r <= 1 pointwise, but no supplied witness exists.
    let bound = ResidualBound::new("r", zero(), one(), CorrectionClass::none());
    assert!(matches!(
        certify_normal_form(&ArithmeticNormalForm::ResidualBound(bound), &empty, &budget),
        Err(NormalFormRefusal::MissingBoundWitness { .. })
    ));

    // 81 - 4 = 11*7 is a pointwise word/exact congruence, not a certificate.
    let congruence =
        ModularCongruenceForm::new("x", "y", CongruenceModulus::Exact { modulus: int(11) }, "q");
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ModularCongruence(congruence),
            &empty,
            &budget
        ),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::NotEntailed { .. },
            ..
        })
    ));

    // raw = corrected with c = 0 satisfies the correction relation pointwise,
    // but no guard bound witness is supplied.
    let correction = ConditionalCorrectionForm {
        width_bits: 8,
        raw: "raw".to_string(),
        corrected: "corrected".to_string(),
        modulus: int(11),
        correction: "c".to_string(),
        correction_bound: ResidualBound::new("c", zero(), one(), CorrectionClass::none()),
        direction: CorrectionDirection::Subtract,
        class: CorrectionClass::subtract_one(),
        mask: None,
    };
    assert!(matches!(
        certify_normal_form(
            &ArithmeticNormalForm::ConditionalCorrection(correction),
            &empty,
            &budget
        ),
        Err(NormalFormRefusal::MissingBoundWitness { .. })
    ));
}

// ---------------------------------------------------------------------------
// 10. Generic code has no target/modulus/register literals
// ---------------------------------------------------------------------------

#[test]
fn generic_normal_form_module_has_no_target_modulus_or_register_literals() {
    let source = fs::read_to_string(repo_root().join("src/tools/arith_derive/normal_forms.rs"))
        .expect("read normal_forms.rs");
    for needle in [
        "carry_s107",
        "sum_s107",
        "tomont_p256",
        "tomont_p384",
        "bignum_cmul_p256",
        "p256",
        "p384",
        "p521",
        "18446744069414584321",
        "18446744073709551615",
        "115792089210356248762697446949407573530086143415290314195533631308867097853951",
    ] {
        assert!(
            !source.contains(needle),
            "normal_forms.rs must not special-case {needle:?}"
        );
    }
}

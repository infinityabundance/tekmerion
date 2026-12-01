//! NOESIS.013/.014/.015 — tests for the assurance-closure admission ledger.
//!
//! The case study uses the **real** P01 antecedents from
//! [`tekmerion::episteme::applicability_calculus::p01`]: the deployed ML-KEM
//! `(n, q) = (256, 3329)`, the deployed ML-DSA `(256, 8_380_417)`, and the
//! synthetic `n = 2^29, q = 6_979_321_901`. Every assertion names a specific claim
//! id and state, not a prose description.
//!
//! Admission authority is a [`ValidatedDerivation`] capability, not an evidence
//! category. The tests below include the negative controls for a hand-built
//! category, a JSON-claimed category, a mismatched statement, a mismatched
//! subject, and an `Inapplicable` verdict.

use tekmerion::episteme::applicability_calculus::{
    p01, Antecedent, Expr, HypKind, Hypothesis, SourceRef, Subject, Verdict, Witness, Witnesses,
};
use tekmerion::episteme::assurance_closure::{
    validate_derivation, AdmissionError, AdmissionLedger, Claim, EffectiveAdmissionState,
    EvidenceCategory, EvidenceItem, Issuance, Reauthorisation, RecordedLocalState,
    RevalidationReport, SourceSnapshot, ValidatedDerivation,
};
use tekmerion::episteme::SchemaError;
use tekmerion::tools::json::{encode, parse, Json};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn subject(pairs: &[(&str, u128)]) -> Subject {
    let mut subject = Subject::new();
    for (name, value) in pairs {
        subject.bind(*name, *value);
    }
    subject
}

/// Integer square root by binary search (independent of the module's iteration).
fn isqrt_oracle(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut lo = 0u128;
    let mut hi = n;
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        if mid <= n / mid {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// The smallest `m` with `q < 2^m`.
fn pow2_bound_for(q: u128) -> u32 {
    let mut m = 0u32;
    while m < 127 && (1u128 << m) <= q {
        m += 1;
    }
    m
}

/// The synthetic case-study parameters, checked against the P01 oracle values.
fn synthetic_values() -> (u128, u128, u32, u64) {
    let n = 1u128 << 29;
    let q = 6_979_321_901u128;
    let m = pow2_bound_for(q);
    let root = isqrt_oracle(q) as u64;
    assert_eq!(n, 536_870_912);
    assert_eq!(13 * n, 6_979_321_856);
    assert_eq!(q, 6_979_321_901, "the smallest prime ≥ 13n");
    assert_eq!(m, 33, "smallest m with q < 2^m");
    assert_eq!(root, 83_542, "isqrt(q)");
    (n, q, m, root)
}

fn synthetic_subject() -> Subject {
    let (n, q, _, _) = synthetic_values();
    subject(&[("n", n), ("q", q)])
}

fn synthetic_witnesses() -> Witnesses {
    let (_, _, m, root) = synthetic_values();
    Witnesses::none()
        .with(3, Witness::Pow2Bound { m })
        .with(4, Witness::PrimeTrialDivision { bound: root })
}

fn foundational() -> EvidenceItem {
    EvidenceItem::foundational(
        "lattices/PaperDefs/P01/Cases.lean@487d55985d80f85f6b749248c513ec43eae38336",
    )
}

/// Rebuild the P01 numeric ML-KEM antecedent with an explicit degree threshold.
/// For `threshold == 29` this is byte-for-byte the module's own antecedent.
fn mlkem_numeric_with_threshold(threshold: u128) -> Antecedent {
    let source = p01::source_at(513);
    Antecedent::new(
        "P01.MLKEMLike.KeyRecovery.Numeric",
        vec![
            Hypothesis::ge(
                Expr::var("n"),
                Expr::pow2(Expr::konst(threshold)),
                source.clone(),
            ),
            Hypothesis::is_power_of_two(Expr::var("n"), source.clone()),
            Hypothesis::le(
                Expr::times(Expr::konst(13), Expr::var("n")),
                Expr::var("q"),
                source.clone(),
            ),
            Hypothesis::pow2_le(Expr::var("q"), Expr::var("n"), source.clone()),
            Hypothesis::prime(Expr::var("q"), source),
        ],
    )
    .expect("a five-hypothesis antecedent is non-empty")
}

/// Mint the admission capability for a request that the checker discharges.
fn token(
    antecedent: &Antecedent,
    subject: &Subject,
    witnesses: &Witnesses,
) -> ValidatedDerivation {
    validate_derivation(antecedent, subject, witnesses)
        .expect("the checker discharges this antecedent on this subject")
}

/// The standard synthetic ML-KEM numeric claim with no capability.
fn synthetic_numeric_claim_without_token(
    id: impl Into<String>,
    evidence: Vec<EvidenceItem>,
) -> Claim {
    Claim::new(
        id,
        p01::mlkem_key_recovery_numeric(),
        synthetic_subject(),
        synthetic_witnesses(),
        evidence,
    )
}

/// The standard synthetic ML-KEM numeric claim with a matching capability.
fn synthetic_numeric_claim(id: impl Into<String>, evidence: Vec<EvidenceItem>) -> Claim {
    let mut claim = synthetic_numeric_claim_without_token(id, evidence);
    claim.derivation = Some(token(&claim.antecedent, &claim.subject, &claim.witnesses));
    claim
}

/// A trivially true antecedent from a distinct source line, for support graphs.
fn trivial_antecedent(label: &str, line: u32) -> Antecedent {
    Antecedent::new(
        label,
        vec![Hypothesis::ge(
            Expr::var("n"),
            Expr::konst(0),
            SourceRef::at("<test>", line),
        )],
    )
    .expect("a one-hypothesis antecedent is non-empty")
}

fn trivial_claim(id: &str, label: &str, line: u32, subject: &Subject) -> Claim {
    let antecedent = trivial_antecedent(label, line);
    let witnesses = Witnesses::none();
    let derivation = token(&antecedent, subject, &witnesses);
    Claim::new(
        id,
        antecedent,
        subject.clone(),
        witnesses,
        vec![foundational()],
    )
    .with_derivation(derivation)
}

// ---------------------------------------------------------------------------
// A. Deployed ML-KEM: a checked violation is recorded, not an error
// ---------------------------------------------------------------------------

#[test]
fn a_deployed_mlkem_is_recorded_inadmissible_with_the_violated_degree() {
    let mut ledger = AdmissionLedger::new();
    let claim = Claim::new(
        "mlkem-deployed",
        p01::mlkem_key_recovery_numeric(),
        subject(&[("n", 256), ("q", 3329)]),
        Witnesses::none(),
        vec![foundational()],
    );
    let issuance = ledger
        .issue(claim)
        .expect("a checked violation is recorded, not returned as an error");

    assert_eq!(issuance.claim_id, "mlkem-deployed");
    assert_eq!(issuance.seq, 1);
    assert_eq!(issuance.supersedes, None);
    assert_eq!(issuance.state, RecordedLocalState::Inadmissible);
    assert_eq!(issuance.derivation, None);

    match &issuance.verdict {
        Verdict::Inapplicable { violated, .. } => {
            assert_eq!(violated.len(), 1, "exactly the degree hypothesis is refuted");
            assert_eq!(violated[0].kind, HypKind::Ge);
            assert_eq!(violated[0].source, p01::source_at(513));
            assert!(violated[0].statement.contains("2^29"));
            assert!(violated[0].detail.contains("256"));
            assert!(violated[0].detail.contains("536870912"));
            assert!(violated[0].detail.contains("false"));
        }
        other => panic!("expected Inapplicable, got {other:?}"),
    }

    // History records the exact violated hypothesis run.
    let history = ledger.history("mlkem-deployed");
    assert_eq!(history.len(), 1);
    match &history[0].verdict {
        Verdict::Inapplicable { violated, .. } => {
            assert_eq!(violated[0].source, p01::source_at(513));
        }
        other => panic!("history must hold the violated run, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// B. A validated capability, not a category, admits; negative controls
// ---------------------------------------------------------------------------

#[test]
fn b_synthetic_is_admissible_only_with_a_validated_capability() {
    let mut ledger = AdmissionLedger::new();

    let admissible = ledger
        .issue(synthetic_numeric_claim("synthetic-num", vec![foundational()]))
        .expect("issue");
    assert_eq!(admissible.state, RecordedLocalState::Admissible);
    assert_eq!(
        admissible.source_snapshot.label,
        "P01.MLKEMLike.KeyRecovery.Numeric"
    );
    assert!(matches!(admissible.verdict, Verdict::Applicable { .. }));
    assert!(admissible.derivation.is_some());

    // Re-issue the same claim with ExpertAssessment and NO capability: the
    // category cannot admit it.
    let expert = ledger
        .issue(synthetic_numeric_claim_without_token(
            "synthetic-num",
            vec![EvidenceItem::new(
                EvidenceCategory::ExpertAssessment,
                "a domain expert asserted it",
            )],
        ))
        .expect("recorded honestly as a refusal, not an error");
    assert_eq!(expert.state, RecordedLocalState::Unresolved);
    assert_eq!(expert.supersedes, Some(admissible.seq));
    assert_eq!(expert.seq, admissible.seq + 1);
    assert_eq!(expert.derivation, None);

    // ComputationalExperiment without a capability is also not admitted.
    let experiment = ledger
        .issue(synthetic_numeric_claim_without_token(
            "synthetic-experiment",
            vec![EvidenceItem::new(
                EvidenceCategory::ComputationalExperiment,
                "a single timing run",
            )],
        ))
        .expect("issue");
    assert_eq!(experiment.state, RecordedLocalState::Unresolved);

    // ConditionalTheorem without a capability is not admitted either.
    let conditional = ledger
        .issue(synthetic_numeric_claim_without_token(
            "synthetic-conditional",
            vec![EvidenceItem::new(
                EvidenceCategory::ConditionalTheorem,
                "P01 implication relative to these assumptions",
            )],
        ))
        .expect("issue");
    assert_eq!(conditional.state, RecordedLocalState::Unresolved);

    // A capability admits even with no classification evidence at all: the
    // capability, not the label, is the authority.
    let token_only = ledger
        .issue(synthetic_numeric_claim("synthetic-token-only", vec![]))
        .expect("issue");
    assert_eq!(token_only.state, RecordedLocalState::Admissible);

    // The classification matrix is reporting metadata only.
    assert!(EvidenceCategory::FoundationalDerivation.is_derivational_classification());
    assert!(EvidenceCategory::ConditionalTheorem.is_derivational_classification());
    for category in [
        EvidenceCategory::Conjecture,
        EvidenceCategory::ComputationalExperiment,
        EvidenceCategory::StatisticalEvidence,
        EvidenceCategory::CryptanalyticResult,
        EvidenceCategory::ConcreteSecurityEstimate,
        EvidenceCategory::ExpertAssessment,
        EvidenceCategory::NormativeStandard,
        EvidenceCategory::OperationalPolicy,
    ] {
        assert!(
            !category.is_derivational_classification(),
            "{category:?} is not a derivation-shaped classification"
        );
    }

    // The original Admissible issuance is preserved in the re-issued claim's history.
    let history = ledger.history("synthetic-num");
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].state, RecordedLocalState::Admissible);
    assert_eq!(history[1].state, RecordedLocalState::Unresolved);
}

// ---------------------------------------------------------------------------
// C. Retiring the P01 degree source is local to the claims that cite it
// ---------------------------------------------------------------------------

#[test]
fn c_retiring_the_degree_source_marks_exactly_the_citing_claims_stale() {
    let mut ledger = AdmissionLedger::new();
    ledger
        .issue(Claim::new(
            "mlkem-deployed",
            p01::mlkem_key_recovery_numeric(),
            subject(&[("n", 256), ("q", 3329)]),
            Witnesses::none(),
            vec![foundational()],
        ))
        .unwrap();
    ledger
        .issue(synthetic_numeric_claim("synthetic-num", vec![foundational()]))
        .unwrap();
    ledger
        .issue(Claim::new(
            "mldsa-deployed",
            p01::mldsa_key_recovery_numeric(),
            subject(&[("n", 256), ("q", 8_380_417)]),
            Witnesses::none(),
            vec![foundational()],
        ))
        .unwrap();

    assert_eq!(
        ledger.recorded_local_state("mlkem-deployed").unwrap(),
        RecordedLocalState::Inadmissible
    );
    assert_eq!(
        ledger.recorded_local_state("synthetic-num").unwrap(),
        RecordedLocalState::Admissible
    );
    assert_eq!(
        ledger.recorded_local_state("mldsa-deployed").unwrap(),
        RecordedLocalState::Inadmissible
    );

    let report = ledger.retire_source(&p01::source_at(513));
    assert_eq!(report.source, "lattices/PaperDefs/P01/Cases.lean:513");
    assert_eq!(report.affected, vec!["mlkem-deployed", "synthetic-num"]);
    assert_eq!(report.unaffected, vec!["mldsa-deployed"]);
    assert!(report.logical_theorem_unchanged);

    assert_eq!(
        ledger.recorded_local_state("mlkem-deployed").unwrap(),
        RecordedLocalState::Stale
    );
    assert_eq!(
        ledger.recorded_local_state("synthetic-num").unwrap(),
        RecordedLocalState::Stale
    );
    // Locality: the ML-DSA claim cites line 542, not 513, so it is untouched.
    assert_eq!(
        ledger.recorded_local_state("mldsa-deployed").unwrap(),
        RecordedLocalState::Inadmissible
    );
    // Effective states agree with the local records here (no dependencies).
    assert_eq!(
        ledger.effective_state("synthetic-num").unwrap(),
        EffectiveAdmissionState::Stale
    );
    assert_eq!(
        ledger.effective_state("mldsa-deployed").unwrap(),
        EffectiveAdmissionState::Inadmissible
    );

    // Retirement does not refute the checked verdict.
    let stale = ledger.current("mlkem-deployed").unwrap();
    assert!(matches!(stale.verdict, Verdict::Inapplicable { .. }));
}

// ---------------------------------------------------------------------------
// D. Revalidation requires an explicit reauthorisation and preserves history
// ---------------------------------------------------------------------------

#[test]
fn d_revalidation_after_retirement_requires_reauthorisation() {
    let mut ledger = AdmissionLedger::new();
    let initial = ledger
        .issue(synthetic_numeric_claim("synthetic-num", vec![foundational()]))
        .unwrap();
    assert_eq!(initial.state, RecordedLocalState::Admissible);
    let initial_bytes = encode(&initial.to_json());

    ledger.retire_source(&p01::source_at(513));
    assert_eq!(
        ledger.recorded_local_state("synthetic-num").unwrap(),
        RecordedLocalState::Stale
    );

    // Resubmitting the same retired source is refused, even with a capability
    // minted from the (unchanged) antecedent.
    let retired_antecedent = mlkem_numeric_with_threshold(20);
    let retired_token = token(
        &retired_antecedent,
        &synthetic_subject(),
        &synthetic_witnesses(),
    );
    let refused = ledger.revalidate(
        "synthetic-num",
        retired_antecedent.clone(),
        synthetic_subject(),
        synthetic_witnesses(),
        vec![foundational()],
        Some(retired_token.clone()),
    );
    assert_eq!(
        refused,
        Err(AdmissionError::RetiredSource {
            claim: "synthetic-num".to_string(),
            source: "lattices/PaperDefs/P01/Cases.lean:513".to_string(),
        })
    );
    // Still stale: the refused request did not change the history.
    assert_eq!(ledger.history("synthetic-num").len(), 2);

    // An explicit, logged reauthorisation is required ...
    let reauthorisation = ledger
        .reauthorise_source(
            &p01::source_at(513),
            "reviewer approved re-checking against the corrected source",
        )
        .expect("a retired source can be reauthorised");
    assert_eq!(reauthorisation.source, "lattices/PaperDefs/P01/Cases.lean:513");
    assert_eq!(ledger.reauthorisations().len(), 1);
    assert!(ledger.reauthorisations()[0].note.contains("reviewer"));

    // ... and then revalidation succeeds.
    let revalidated = ledger
        .revalidate(
            "synthetic-num",
            retired_antecedent,
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
            Some(retired_token),
        )
        .unwrap();
    assert_eq!(revalidated.state, RecordedLocalState::Admissible);
    assert!(revalidated.seq > initial.seq);
    assert!(matches!(revalidated.verdict, Verdict::Applicable { .. }));
    assert_eq!(revalidated.note, "revalidated");

    let history = ledger.history("synthetic-num");
    assert_eq!(history.len(), 3, "issue, stale transition, revalidation");
    assert_eq!(history[1].state, RecordedLocalState::Stale);
    assert_eq!(history[2].state, RecordedLocalState::Admissible);
    assert_eq!(history[2].supersedes, Some(history[1].seq));

    // The original issuance is still retrievable byte-for-byte.
    assert_eq!(encode(&history[0].to_json()), initial_bytes);
    assert_eq!(history[0], initial);
    assert_eq!(
        ledger.effective_state("synthetic-num").unwrap(),
        EffectiveAdmissionState::Admissible
    );
}

// ---------------------------------------------------------------------------
// E. Well-foundedness: cycles and self-edges are refused
// ---------------------------------------------------------------------------

#[test]
fn e_cyclic_and_self_support_are_refused() {
    let mut ledger = AdmissionLedger::new();
    for id in ["a", "b"] {
        ledger.issue(synthetic_numeric_claim(id, vec![foundational()])).unwrap();
    }

    ledger.add_dependency("a", "b").expect("a supports b is acyclic");
    assert_eq!(ledger.supports_of("a"), vec!["b".to_string()]);
    assert_eq!(ledger.dependencies_of("b"), vec!["a".to_string()]);
    assert!(ledger.is_well_founded("b").unwrap());
    assert_eq!(
        ledger.effective_state("b").unwrap(),
        EffectiveAdmissionState::Admissible
    );

    assert_eq!(
        ledger.add_dependency("b", "a"),
        Err(AdmissionError::DependencyCycle {
            edge: ("b".to_string(), "a".to_string())
        })
    );
    assert_eq!(
        ledger.add_dependency("a", "a"),
        Err(AdmissionError::SelfDependency("a".to_string()))
    );
    assert_eq!(
        ledger.add_dependency("a", "missing"),
        Err(AdmissionError::UnknownClaim("missing".to_string()))
    );

    // Refused edges do not disturb any admission state.
    assert_eq!(
        ledger.recorded_local_state("a").unwrap(),
        RecordedLocalState::Admissible
    );
    assert_eq!(
        ledger.recorded_local_state("b").unwrap(),
        RecordedLocalState::Admissible
    );
}

// ---------------------------------------------------------------------------
// F. Fail-closed: missing witness or an opaque premise is never admissible
// ---------------------------------------------------------------------------

#[test]
fn f_missing_witness_or_opaque_hypothesis_is_unresolved() {
    let mut ledger = AdmissionLedger::new();

    // Drop the Prime witness: the Prime hypothesis stays pending.
    let (_, _, m, _) = synthetic_values();
    let missing = ledger
        .issue(Claim::new(
            "synthetic-missing-prime-witness",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            Witnesses::none().with(3, Witness::Pow2Bound { m }),
            vec![foundational()],
        ))
        .unwrap();
    assert_eq!(missing.state, RecordedLocalState::Unresolved);
    match &missing.verdict {
        Verdict::Unresolved { pending, .. } => {
            assert!(pending.iter().any(|check| check.kind == HypKind::Prime));
        }
        other => panic!("expected Unresolved, got {other:?}"),
    }

    // The full theorem has correspondence obligations pending: Unresolved even
    // with every numeric witness, and the conclusion is not among the pending.
    let opaque = ledger
        .issue(Claim::new(
            "synthetic-with-correspondence",
            p01::mlkem_key_recovery_full().antecedent(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
        ))
        .unwrap();
    assert_eq!(opaque.state, RecordedLocalState::Unresolved);
    match &opaque.verdict {
        Verdict::Unresolved { pending, .. } => {
            assert!(!pending.is_empty());
            assert!(pending
                .iter()
                .all(|check| check.kind == HypKind::Opaque));
            assert!(pending
                .iter()
                .all(|check| !check.statement.contains("SolvesAllInstancesButFraction")));
        }
        other => panic!("expected Unresolved, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// G. JSON round-trips
// ---------------------------------------------------------------------------

#[test]
fn g_issuances_and_reports_round_trip_through_json() {
    let mut ledger = AdmissionLedger::new();
    ledger
        .issue(Claim::new(
            "mlkem-deployed",
            p01::mlkem_key_recovery_numeric(),
            subject(&[("n", 256), ("q", 3329)]),
            Witnesses::none(),
            vec![foundational()],
        ))
        .unwrap();
    ledger
        .issue(synthetic_numeric_claim("synthetic-num", vec![foundational()]))
        .unwrap();

    // An Admissible issuance (with a witness-derived verdict, a capability record
    // and a canonical snapshot).
    let issuance = ledger.current("synthetic-num").unwrap().clone();
    let decoded = Issuance::from_json(
        &parse(encode(&issuance.to_json()).as_bytes()).expect("issuance JSON parses"),
    )
    .expect("issuance decodes");
    assert_eq!(issuance, decoded);

    // An Inadmissible issuance.
    let inadmissible = ledger.current("mlkem-deployed").unwrap().clone();
    let decoded = Issuance::from_json(
        &parse(encode(&inadmissible.to_json()).as_bytes()).expect("issuance JSON parses"),
    )
    .expect("issuance decodes");
    assert_eq!(inadmissible, decoded);

    // A revalidation report.
    let report = ledger.retire_source(&p01::source_at(513));
    let decoded = RevalidationReport::from_json(
        &parse(encode(&report.to_json()).as_bytes()).expect("report JSON parses"),
    )
    .expect("report decodes");
    assert_eq!(report, decoded);

    // A logged reauthorisation (data, not a capability).
    let reauthorisation = ledger
        .reauthorise_source(&p01::source_at(513), "logged reauthorisation")
        .unwrap();
    let decoded = Reauthorisation::from_json(
        &parse(encode(&reauthorisation.to_json()).as_bytes()).expect("reauthorisation JSON parses"),
    )
    .expect("reauthorisation decodes");
    assert_eq!(reauthorisation, decoded);
}

// ---------------------------------------------------------------------------
// H. Mutation controls
// ---------------------------------------------------------------------------

#[test]
fn h_mutation_controls() {
    // (i) Retracting the capability downgrades Admissible -> Unresolved.
    let mut ledger = AdmissionLedger::new();
    let admissible = ledger
        .issue(synthetic_numeric_claim("synthetic-num", vec![foundational()]))
        .unwrap();
    assert_eq!(admissible.state, RecordedLocalState::Admissible);
    let retracted = ledger
        .issue(synthetic_numeric_claim_without_token("synthetic-num", vec![]))
        .unwrap();
    assert_eq!(retracted.state, RecordedLocalState::Unresolved);
    assert_eq!(retracted.supersedes, Some(admissible.seq));
    assert_eq!(
        ledger.recorded_local_state("synthetic-num").unwrap(),
        RecordedLocalState::Unresolved
    );
    assert_eq!(
        ledger.history("synthetic-num")[0].state,
        RecordedLocalState::Admissible,
        "the earlier admission is preserved"
    );

    // (ii) Retiring an unrelated source changes no state.
    ledger
        .issue(Claim::new(
            "mldsa-deployed",
            p01::mldsa_key_recovery_numeric(),
            subject(&[("n", 256), ("q", 8_380_417)]),
            Witnesses::none(),
            vec![foundational()],
        ))
        .unwrap();
    let before: Vec<(String, RecordedLocalState)> = ledger
        .claim_ids()
        .into_iter()
        .map(|id| {
            let state = ledger.recorded_local_state(&id).unwrap();
            (id, state)
        })
        .collect();
    let report = ledger.retire_source(&p01::source_at(999));
    assert!(report.affected.is_empty());
    assert_eq!(
        report.unaffected,
        vec!["mldsa-deployed".to_string(), "synthetic-num".to_string()]
    );
    for (id, state) in before {
        assert_eq!(
            ledger.recorded_local_state(&id).unwrap(),
            state,
            "unrelated source changed the state of {id}"
        );
    }

    // (iii) Changing the antecedent threshold cannot yield Admissible unless the
    // ledger actually re-runs the check: a raised threshold is refuted. No
    // capability can be minted for the refuted antecedent, yet revalidation still
    // records the checked refusal.
    let mut ledger2 = AdmissionLedger::new();
    let ok = ledger2
        .issue(synthetic_numeric_claim("synthetic-num", vec![foundational()]))
        .unwrap();
    assert_eq!(ok.state, RecordedLocalState::Admissible);
    assert_eq!(
        validate_derivation(
            &mlkem_numeric_with_threshold(40),
            &synthetic_subject(),
            &synthetic_witnesses(),
        ),
        Err(AdmissionError::NotApplicable {
            verdict: "Inapplicable"
        })
    );
    let raised = ledger2
        .revalidate(
            "synthetic-num",
            mlkem_numeric_with_threshold(40),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
            None,
        )
        .unwrap();
    assert_eq!(raised.state, RecordedLocalState::Inadmissible);
    match &raised.verdict {
        Verdict::Inapplicable { violated, .. } => {
            assert_eq!(violated.len(), 1);
            assert_eq!(violated[0].kind, HypKind::Ge);
            assert!(violated[0].detail.contains("536870912"));
        }
        other => panic!("a raised threshold must be re-checked and refuted, got {other:?}"),
    }
    assert_eq!(
        ledger2.recorded_local_state("synthetic-num").unwrap(),
        RecordedLocalState::Inadmissible
    );
}

// ---------------------------------------------------------------------------
// I. Defect 2(a,d): a declared category confers no admission
// ---------------------------------------------------------------------------

#[test]
fn i_a_declared_category_confers_no_admission() {
    let mut ledger = AdmissionLedger::new();

    // (a) A hand-built FoundationalDerivation item with no capability. The
    // verdict is Applicable, but the claim is not admitted.
    let forged = ledger
        .issue(synthetic_numeric_claim_without_token(
            "forged-category",
            vec![EvidenceItem::foundational("this string claims to be foundational")],
        ))
        .unwrap();
    assert!(matches!(forged.verdict, Verdict::Applicable { .. }));
    assert_eq!(forged.state, RecordedLocalState::Unresolved);
    assert_eq!(forged.derivation, None);

    // (d) A JSON blob claiming `foundational_derivation` decodes as a record but
    // still yields no admission.
    let decoded_item = EvidenceItem::from_json(
        &parse(br#"{"category":"foundational_derivation","reference":"the JSON says so"}"#)
            .expect("evidence JSON parses"),
    )
    .expect("evidence decodes");
    assert_eq!(
        decoded_item.category,
        EvidenceCategory::FoundationalDerivation
    );
    let json_forged = ledger
        .issue(synthetic_numeric_claim_without_token(
            "json-forged-category",
            vec![decoded_item],
        ))
        .unwrap();
    assert!(matches!(json_forged.verdict, Verdict::Applicable { .. }));
    assert_eq!(json_forged.state, RecordedLocalState::Unresolved);

    // The same request WITH a capability is admitted even with no category at
    // all; the capability is the authority.
    let with_capability = ledger
        .issue(synthetic_numeric_claim("with-capability", vec![]))
        .unwrap();
    assert_eq!(with_capability.state, RecordedLocalState::Admissible);
    assert!(with_capability.derivation.is_some());
}

// ---------------------------------------------------------------------------
// J. Defect 2(b,c): the capability is bound to statement and subject
// ---------------------------------------------------------------------------

#[test]
fn j_a_capability_is_bound_to_its_statement_and_subject() {
    let witnesses = Witnesses::none();

    // (b) A capability minted for theorem X cannot admit claim Y.
    let subject_x = subject(&[("n", 1)]);
    let antecedent_x = trivial_antecedent("X", 300);
    let capability_x = token(&antecedent_x, &subject_x, &witnesses);
    let mut ledger = AdmissionLedger::new();
    let claim_y = Claim::new(
        "claim-y",
        trivial_antecedent("Y", 301),
        subject_x.clone(),
        witnesses.clone(),
        vec![foundational()],
    )
    .with_derivation(capability_x);
    let issuance_y = ledger.issue(claim_y).unwrap();
    assert!(matches!(issuance_y.verdict, Verdict::Applicable { .. }));
    assert_eq!(issuance_y.state, RecordedLocalState::Inadmissible);

    // (c) A capability minted for subject S cannot admit subject S'.
    let mut ledger = AdmissionLedger::new();
    let subject_s = subject(&[("n", 1)]);
    let subject_s_prime = subject(&[("n", 2)]);
    let antecedent_s = trivial_antecedent("S", 302);
    let capability_s = token(&antecedent_s, &subject_s, &witnesses);
    let claim_s_prime = Claim::new(
        "claim-s-prime",
        antecedent_s,
        subject_s_prime,
        witnesses.clone(),
        vec![foundational()],
    )
    .with_derivation(capability_s);
    let issuance_s_prime = ledger.issue(claim_s_prime).unwrap();
    assert!(matches!(issuance_s_prime.verdict, Verdict::Applicable { .. }));
    assert_eq!(issuance_s_prime.state, RecordedLocalState::Inadmissible);

    // A mutated antecedent with the same label but a different constant also
    // fails the antecedent binding.
    let mut ledger = AdmissionLedger::new();
    let capability_29 = token(
        &mlkem_numeric_with_threshold(29),
        &synthetic_subject(),
        &synthetic_witnesses(),
    );
    let claim_mutated = Claim::new(
        "claim-mutated",
        mlkem_numeric_with_threshold(28),
        synthetic_subject(),
        synthetic_witnesses(),
        vec![foundational()],
    )
    .with_derivation(capability_29);
    let issuance_mutated = ledger.issue(claim_mutated).unwrap();
    assert!(matches!(
        issuance_mutated.verdict,
        Verdict::Applicable { .. }
    ));
    assert_eq!(issuance_mutated.state, RecordedLocalState::Inadmissible);
}

// ---------------------------------------------------------------------------
// K. Defect 2(e): only an Applicable verdict can mint a capability
// ---------------------------------------------------------------------------

#[test]
fn k_only_an_applicable_verdict_can_mint_a_capability() {
    // An Inapplicable verdict yields no capability.
    let deployed = subject(&[("n", 256), ("q", 3329)]);
    assert_eq!(
        validate_derivation(
            &p01::mlkem_key_recovery_numeric(),
            &deployed,
            &Witnesses::none(),
        ),
        Err(AdmissionError::NotApplicable {
            verdict: "Inapplicable"
        })
    );

    // An Unresolved verdict yields no capability either.
    let (_, _, m, _) = synthetic_values();
    assert_eq!(
        validate_derivation(
            &p01::mlkem_key_recovery_numeric(),
            &synthetic_subject(),
            &Witnesses::none().with(3, Witness::Pow2Bound { m }),
        ),
        Err(AdmissionError::NotApplicable {
            verdict: "Unresolved"
        })
    );

    // Consequently a deployed refuted claim remains Inadmissible even when a
    // category is supplied.
    let mut ledger = AdmissionLedger::new();
    let issuance = ledger
        .issue(Claim::new(
            "deployed",
            p01::mlkem_key_recovery_numeric(),
            deployed,
            Witnesses::none(),
            vec![foundational()],
        ))
        .unwrap();
    assert_eq!(issuance.state, RecordedLocalState::Inadmissible);
}

// ---------------------------------------------------------------------------
// L. Defect 3: effective admission propagates retirement and reauthorisation
// ---------------------------------------------------------------------------

#[test]
fn l_effective_state_propagates_retirement_and_reauthorisation() {
    let mut ledger = AdmissionLedger::new();
    let subj = subject(&[("n", 1)]);
    for (id, line) in [("A", 100u32), ("B", 101), ("C", 102), ("D", 200)] {
        ledger
            .issue(trivial_claim(id, id, line, &subj))
            .expect("issue");
    }
    // A -> B -> C. D is unrelated.
    ledger.add_dependency("A", "B").unwrap();
    ledger.add_dependency("B", "C").unwrap();
    for id in ["A", "B", "C", "D"] {
        assert_eq!(
            ledger.effective_state(id).unwrap(),
            EffectiveAdmissionState::Admissible
        );
    }

    // Retire A's source. Only A's snapshot cites it, so only A is locally Stale.
    let report = ledger.retire_source(&SourceRef::at("<test>", 100));
    assert_eq!(report.affected, vec!["A"]);
    assert_eq!(
        report.unaffected,
        vec!["B".to_string(), "C".to_string(), "D".to_string()]
    );
    assert_eq!(
        ledger.recorded_local_state("A").unwrap(),
        RecordedLocalState::Stale
    );
    // B and C still record local success, but are not effectively admissible.
    assert_eq!(
        ledger.recorded_local_state("B").unwrap(),
        RecordedLocalState::Admissible
    );
    assert_eq!(
        ledger.recorded_local_state("C").unwrap(),
        RecordedLocalState::Admissible
    );
    assert_ne!(
        ledger.effective_state("B").unwrap(),
        EffectiveAdmissionState::Admissible
    );
    assert_ne!(
        ledger.effective_state("C").unwrap(),
        EffectiveAdmissionState::Admissible
    );
    assert_eq!(
        ledger.effective_state("B").unwrap(),
        EffectiveAdmissionState::Stale
    );
    assert_eq!(
        ledger.effective_state("C").unwrap(),
        EffectiveAdmissionState::Stale
    );
    // The unrelated claim is unaffected.
    assert_eq!(
        ledger.effective_state("D").unwrap(),
        EffectiveAdmissionState::Admissible
    );

    // Resubmitting the same retired source is refused.
    let antecedent_a = trivial_antecedent("A", 100);
    let witnesses = Witnesses::none();
    let token_a = token(&antecedent_a, &subj, &witnesses);
    let refused = ledger.revalidate(
        "A",
        antecedent_a.clone(),
        subj.clone(),
        witnesses.clone(),
        vec![foundational()],
        Some(token_a.clone()),
    );
    assert_eq!(
        refused,
        Err(AdmissionError::RetiredSource {
            claim: "A".to_string(),
            source: "<test>:100".to_string(),
        })
    );
    assert_ne!(
        ledger.effective_state("A").unwrap(),
        EffectiveAdmissionState::Admissible
    );

    // Explicit, logged reauthorisation.
    let reauthorisation = ledger
        .reauthorise_source(
            &SourceRef::at("<test>", 100),
            "reviewer approved the corrected source",
        )
        .expect("a retired source can be reauthorised");
    assert_eq!(reauthorisation.source, "<test>:100");
    assert_eq!(ledger.reauthorisations().len(), 1);

    // Revalidation with the same source now succeeds and is logged; the whole
    // closure becomes effectively admissible again.
    let revalidated = ledger
        .revalidate(
            "A",
            antecedent_a,
            subj.clone(),
            witnesses,
            vec![foundational()],
            Some(token_a),
        )
        .expect("revalidation after reauthorisation");
    assert_eq!(revalidated.state, RecordedLocalState::Admissible);
    assert_eq!(revalidated.note, "revalidated");
    for id in ["A", "B", "C", "D"] {
        assert_eq!(
            ledger.effective_state(id).unwrap(),
            EffectiveAdmissionState::Admissible,
            "{id} should be effectively admissible again"
        );
    }
}

// ---------------------------------------------------------------------------
// M. Defect 4: the snapshot digest binds the antecedent AST, subject, witnesses
// ---------------------------------------------------------------------------

#[test]
fn m_snapshot_digest_binds_the_antecedent_ast() {
    let subj = synthetic_subject();
    let witnesses = synthetic_witnesses();
    let a29 = mlkem_numeric_with_threshold(29);
    let a28 = mlkem_numeric_with_threshold(28);
    let s29 = SourceSnapshot::of(&a29, &subj, &witnesses);
    let s28 = SourceSnapshot::of(&a28, &subj, &witnesses);

    // A changed constant changes the canonical encoding and therefore the digest.
    assert_ne!(s29.canonical, s28.canonical);
    assert_ne!(
        s29.digest, s28.digest,
        "n ≥ 2^29 and n ≥ 2^8-like changes must not share a digest"
    );

    // The valid snapshot round-trips and recomputes its digest.
    let round = SourceSnapshot::from_json(
        &parse(encode(&s29.to_json()).as_bytes()).expect("snapshot JSON parses"),
    )
    .expect("snapshot decodes");
    assert_eq!(round, s29);

    // Tampering with the stored digest is refused by `from_json`.
    let mut tampered = s29.to_json();
    if let Json::Obj(fields) = &mut tampered {
        fields.insert("digest".to_string(), Json::Str("f".repeat(64)));
    }
    match SourceSnapshot::from_json(&tampered) {
        Err(SchemaError::BadDigest(_)) => {}
        other => panic!("a tampered digest must be refused, got {other:?}"),
    }

    // Changing the subject or the witnesses changes the digest too.
    let other_subject = subject(&[("n", 1u128 << 30), ("q", 1)]);
    let s_other_subject = SourceSnapshot::of(&a29, &other_subject, &witnesses);
    assert_ne!(s29.digest, s_other_subject.digest);
    let s_other_witnesses = SourceSnapshot::of(&a29, &subj, &Witnesses::none());
    assert_ne!(s29.digest, s_other_witnesses.digest);
}

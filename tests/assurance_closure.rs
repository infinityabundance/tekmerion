//! NOESIS.013/.014/.015 — tests for the assurance-closure admission ledger.
//!
//! The case study uses the **real** P01 antecedents from
//! [`tekmerion::episteme::applicability_calculus::p01`]: the deployed ML-KEM
//! `(n, q) = (256, 3329)`, the deployed ML-DSA `(256, 8_380_417)`, and the
//! synthetic `n = 2^29, q = 6_979_321_901`. Every assertion names a specific claim
//! id and state, not a prose description.

use tekmerion::episteme::applicability_calculus::{
    p01, Antecedent, Expr, HypKind, Hypothesis, Subject, Verdict, Witness, Witnesses,
};
use tekmerion::episteme::assurance_closure::{
    AdmissionError, AdmissionLedger, AdmissionState, Claim, EvidenceCategory, EvidenceItem,
    Issuance, RevalidationReport,
};
use tekmerion::tools::json::{encode, parse};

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
    assert_eq!(issuance.state, AdmissionState::Inadmissible);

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
// B. Synthetic positive only with derivational evidence; negative controls
// ---------------------------------------------------------------------------

#[test]
fn b_synthetic_is_admissible_only_with_derivational_evidence() {
    let mut ledger = AdmissionLedger::new();

    let admissible = ledger
        .issue(Claim::new(
            "synthetic-num",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
        ))
        .expect("issue");
    assert_eq!(admissible.state, AdmissionState::Admissible);
    assert_eq!(admissible.source_snapshot.label, "P01.MLKEMLike.KeyRecovery.Numeric");
    assert!(matches!(admissible.verdict, Verdict::Applicable { .. }));

    // Re-issue the same claim with only ExpertAssessment: refused (Inadmissible).
    let expert = ledger
        .issue(Claim::new(
            "synthetic-num",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![EvidenceItem::new(
                EvidenceCategory::ExpertAssessment,
                "a domain expert asserted it",
            )],
        ))
        .expect("recorded honestly as a refusal, not an error");
    assert_eq!(expert.state, AdmissionState::Inadmissible);
    assert_eq!(expert.supersedes, Some(admissible.seq));
    assert_eq!(expert.seq, admissible.seq + 1);

    // A distinct claim with only ComputationalExperiment evidence is also refused.
    let experiment = ledger
        .issue(Claim::new(
            "synthetic-experiment",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![EvidenceItem::new(
                EvidenceCategory::ComputationalExperiment,
                "a single timing run",
            )],
        ))
        .expect("issue");
    assert_eq!(experiment.state, AdmissionState::Inadmissible);

    // A ConditionalTheorem may support Applicable when the antecedent is its assumptions.
    let conditional = ledger
        .issue(Claim::new(
            "synthetic-conditional",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![EvidenceItem::new(
                EvidenceCategory::ConditionalTheorem,
                "P01 implication relative to these assumptions",
            )],
        ))
        .expect("issue");
    assert_eq!(conditional.state, AdmissionState::Admissible);

    // The permitted set is exactly {FoundationalDerivation, ConditionalTheorem}.
    assert!(EvidenceCategory::FoundationalDerivation.may_support_applicable());
    assert!(EvidenceCategory::ConditionalTheorem.may_support_applicable());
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
            !category.may_support_applicable(),
            "{category:?} must never support an Applicable admission"
        );
    }

    // The original Admissible issuance is preserved in the re-issued claim's history.
    let history = ledger.history("synthetic-num");
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].state, AdmissionState::Admissible);
    assert_eq!(history[1].state, AdmissionState::Inadmissible);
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
        .issue(Claim::new(
            "synthetic-num",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
        ))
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
        ledger.current_state("mlkem-deployed").unwrap(),
        AdmissionState::Inadmissible
    );
    assert_eq!(
        ledger.current_state("synthetic-num").unwrap(),
        AdmissionState::Admissible
    );
    assert_eq!(
        ledger.current_state("mldsa-deployed").unwrap(),
        AdmissionState::Inadmissible
    );

    let report = ledger.retire_source(&p01::source_at(513));
    assert_eq!(report.source, "lattices/PaperDefs/P01/Cases.lean:513");
    assert_eq!(report.affected, vec!["mlkem-deployed", "synthetic-num"]);
    assert_eq!(report.unaffected, vec!["mldsa-deployed"]);
    assert!(report.logical_theorem_unchanged);

    assert_eq!(
        ledger.current_state("mlkem-deployed").unwrap(),
        AdmissionState::Stale
    );
    assert_eq!(
        ledger.current_state("synthetic-num").unwrap(),
        AdmissionState::Stale
    );
    // Locality: the ML-DSA claim cites line 542, not 513, so it is untouched.
    assert_eq!(
        ledger.current_state("mldsa-deployed").unwrap(),
        AdmissionState::Inadmissible
    );

    // Retirement does not refute the checked verdict.
    let stale = ledger.current("mlkem-deployed").unwrap();
    assert!(matches!(stale.verdict, Verdict::Inapplicable { .. }));
}

// ---------------------------------------------------------------------------
// D. Revalidation after retirement appends and preserves earlier history
// ---------------------------------------------------------------------------

#[test]
fn d_revalidation_after_retirement_appends_and_preserves_history() {
    let mut ledger = AdmissionLedger::new();
    let initial = ledger
        .issue(Claim::new(
            "synthetic-num",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
        ))
        .unwrap();
    assert_eq!(initial.state, AdmissionState::Admissible);
    let initial_bytes = encode(&initial.to_json());

    ledger.retire_source(&p01::source_at(513));
    assert_eq!(
        ledger.current_state("synthetic-num").unwrap(),
        AdmissionState::Stale
    );

    // Mutated antecedent: lower the degree threshold from 2^29 to 2^20.
    let revalidated = ledger
        .revalidate(
            "synthetic-num",
            mlkem_numeric_with_threshold(20),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
        )
        .unwrap();
    assert_eq!(revalidated.state, AdmissionState::Admissible);
    assert!(revalidated.seq > initial.seq);
    assert!(matches!(revalidated.verdict, Verdict::Applicable { .. }));

    let history = ledger.history("synthetic-num");
    assert_eq!(history.len(), 3, "issue, stale transition, revalidation");
    assert_eq!(history[1].state, AdmissionState::Stale);
    assert_eq!(history[2].state, AdmissionState::Admissible);
    assert_eq!(history[2].supersedes, Some(history[1].seq));

    // The original issuance is still retrievable byte-for-byte.
    assert_eq!(encode(&history[0].to_json()), initial_bytes);
    assert_eq!(history[0], initial);
}

// ---------------------------------------------------------------------------
// E. Well-foundedness: cycles and self-edges are refused
// ---------------------------------------------------------------------------

#[test]
fn e_cyclic_and_self_support_are_refused() {
    let mut ledger = AdmissionLedger::new();
    for id in ["a", "b"] {
        ledger
            .issue(Claim::new(
                id,
                p01::mlkem_key_recovery_numeric(),
                synthetic_subject(),
                synthetic_witnesses(),
                vec![foundational()],
            ))
            .unwrap();
    }

    ledger.add_dependency("a", "b").expect("a supports b is acyclic");
    assert_eq!(ledger.supports_of("a"), vec!["b".to_string()]);
    assert_eq!(ledger.dependencies_of("b"), vec!["a".to_string()]);
    assert!(ledger.is_well_founded("b").unwrap());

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
    assert_eq!(ledger.current_state("a").unwrap(), AdmissionState::Admissible);
    assert_eq!(ledger.current_state("b").unwrap(), AdmissionState::Admissible);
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
    assert_eq!(missing.state, AdmissionState::Unresolved);
    match &missing.verdict {
        Verdict::Unresolved { pending, .. } => {
            assert!(pending.iter().any(|check| check.kind == HypKind::Prime));
        }
        other => panic!("expected Unresolved, got {other:?}"),
    }

    // An Opaque premise present: Unresolved even with every numeric witness.
    let opaque = ledger
        .issue(Claim::new(
            "synthetic-with-opaque",
            p01::mlkem_key_recovery_full(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
        ))
        .unwrap();
    assert_eq!(opaque.state, AdmissionState::Unresolved);
    match &opaque.verdict {
        Verdict::Unresolved { pending, .. } => {
            assert!(!pending.is_empty());
            assert!(pending
                .iter()
                .all(|check| check.kind == HypKind::Opaque));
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
        .issue(Claim::new(
            "synthetic-num",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
        ))
        .unwrap();

    // An Admissible issuance (with a witness-derived verdict and a snapshot).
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
}

// ---------------------------------------------------------------------------
// H. Mutation controls
// ---------------------------------------------------------------------------

#[test]
fn h_mutation_controls() {
    // (i) Retracting evidence downgrades Admissible -> Unresolved on re-issue.
    let mut ledger = AdmissionLedger::new();
    let admissible = ledger
        .issue(Claim::new(
            "synthetic-num",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
        ))
        .unwrap();
    assert_eq!(admissible.state, AdmissionState::Admissible);
    let retracted = ledger
        .issue(Claim::new(
            "synthetic-num",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![],
        ))
        .unwrap();
    assert_eq!(retracted.state, AdmissionState::Unresolved);
    assert_eq!(retracted.supersedes, Some(admissible.seq));
    assert_eq!(
        ledger.current_state("synthetic-num").unwrap(),
        AdmissionState::Unresolved
    );
    assert_eq!(
        ledger.history("synthetic-num")[0].state,
        AdmissionState::Admissible,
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
    let before: Vec<(String, AdmissionState)> = ledger
        .claim_ids()
        .into_iter()
        .map(|id| {
            let state = ledger.current_state(&id).unwrap();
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
            ledger.current_state(&id).unwrap(),
            state,
            "unrelated source changed the state of {id}"
        );
    }

    // (iii) Changing the antecedent threshold cannot yield Admissible unless the
    // ledger actually re-runs the check: a raised threshold is refuted.
    let mut ledger2 = AdmissionLedger::new();
    let ok = ledger2
        .issue(Claim::new(
            "synthetic-num",
            p01::mlkem_key_recovery_numeric(),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
        ))
        .unwrap();
    assert_eq!(ok.state, AdmissionState::Admissible);
    let raised = ledger2
        .revalidate(
            "synthetic-num",
            mlkem_numeric_with_threshold(40),
            synthetic_subject(),
            synthetic_witnesses(),
            vec![foundational()],
        )
        .unwrap();
    assert_eq!(raised.state, AdmissionState::Inadmissible);
    match &raised.verdict {
        Verdict::Inapplicable { violated, .. } => {
            assert_eq!(violated.len(), 1);
            assert_eq!(violated[0].kind, HypKind::Ge);
            assert!(violated[0].detail.contains("536870912"));
        }
        other => panic!("a raised threshold must be re-checked and refuted, got {other:?}"),
    }
    assert_eq!(
        ledger2.current_state("synthetic-num").unwrap(),
        AdmissionState::Inadmissible
    );
}

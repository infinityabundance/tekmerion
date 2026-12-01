//! NOESIS.009/.010 — tests for the checked applicability calculus.
//!
//! Each test asserts on the *specific* verdict and the *specific* responsible
//! hypothesis, not a vague message. The differential-oracle test is independent
//! of the module's own arithmetic: it re-implements the comparisons with
//! `i128`/`u128` and a binary-search integer square root over an exhaustive
//! small domain.

use tekmerion::episteme::applicability_calculus::{
    check, p01, to_mechanism, Antecedent, Expr, HypKind, Hypothesis, SourceRef, Subject, Verdict,
    Witness, Witnesses,
};
use tekmerion::episteme::{Mechanism, SchemaError};
use tekmerion::tools::json::{encode, parse};

// ---------------------------------------------------------------------------
// Small independent oracles
// ---------------------------------------------------------------------------

fn subject(pairs: &[(&str, u128)]) -> Subject {
    let mut subject = Subject::new();
    for (name, value) in pairs {
        subject.bind(*name, *value);
    }
    subject
}

fn synthetic(line: u32) -> SourceRef {
    SourceRef::at("<synthetic>", line)
}

/// Integer square root by binary search (independent of the module's Newton
/// iteration).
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

/// Trial-division primality (independent of the module's checker).
fn is_prime_oracle(q: u128) -> bool {
    if q < 2 {
        return false;
    }
    let mut d = 2u128;
    while d <= q / d {
        if q % d == 0 {
            return false;
        }
        d += 1;
    }
    true
}

fn smallest_prime_at_least(mut x: u128) -> u128 {
    if x <= 2 {
        return 2;
    }
    if x % 2 == 0 {
        x += 1;
    }
    loop {
        if is_prime_oracle(x) {
            return x;
        }
        x += 2;
    }
}

/// The smallest `m` with `q < 2^m`.
fn pow2_bound_for(q: u128) -> u32 {
    let mut m = 0u32;
    while m < 127 && (1u128 << m) <= q {
        m += 1;
    }
    m
}

fn single(hypothesis: Hypothesis) -> Antecedent {
    Antecedent::new("oracle", vec![hypothesis]).expect("a one-hypothesis antecedent is non-empty")
}

fn assert_degree_violation(
    verdict: Verdict,
    expected_power: &str,
    expected_degree: &str,
    expected_bound: &str,
) {
    match verdict {
        Verdict::Inapplicable { violated, .. } => {
            assert_eq!(
                violated.len(),
                1,
                "expected exactly one violation, got {violated:?}"
            );
            let violation = &violated[0];
            assert_eq!(violation.kind, HypKind::Ge, "the degree bound is a ≥");
            assert!(
                violation.statement.contains(expected_power),
                "statement = {:?}",
                violation.statement
            );
            assert!(
                !violation.statement.contains("13 * n"),
                "the refused hypothesis is the degree, not the 13n lower bound: {:?}",
                violation.statement
            );
            assert!(
                violation.detail.contains(expected_degree),
                "detail = {:?}",
                violation.detail
            );
            assert!(
                violation.detail.contains(expected_bound),
                "detail = {:?}",
                violation.detail
            );
            assert!(
                violation.detail.contains("false"),
                "detail = {:?}",
                violation.detail
            );
        }
        other => panic!("expected Inapplicable, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// A. Real negative control: deployed ML-KEM
// ---------------------------------------------------------------------------

#[test]
fn a_deployed_mlkem_is_inapplicable_on_the_degree() {
    let subj = subject(&[("n", 256), ("q", 3329)]);

    // Full antecedent (numeric + correspondence obligations).
    assert_degree_violation(
        check(
            &p01::mlkem_key_recovery_full().antecedent(),
            &subj,
            &Witnesses::none(),
        ),
        "2^29",
        "256",
        "536870912",
    );

    // Numeric-only antecedent.
    assert_degree_violation(
        check(&p01::mlkem_key_recovery_numeric(), &subj, &Witnesses::none()),
        "2^29",
        "256",
        "536870912",
    );

    // The refusal is correctly attributed to the degree: 13·256 = 3328 ≤ 3329.
    let lower_bound = 13u128 * 256;
    let modulus = 3329u128;
    assert_eq!(lower_bound, 3328);
    assert!(lower_bound <= modulus);
}

// ---------------------------------------------------------------------------
// B. Deployed ML-DSA
// ---------------------------------------------------------------------------

#[test]
fn b_deployed_mldsa_is_inapplicable_on_the_degree() {
    let subj = subject(&[("n", 256), ("q", 8_380_417)]);

    assert_degree_violation(
        check(
            &p01::mldsa_key_recovery_full().antecedent(),
            &subj,
            &Witnesses::none(),
        ),
        "2^30",
        "256",
        "1073741824",
    );
    assert_degree_violation(
        check(&p01::mldsa_key_recovery_numeric(), &subj, &Witnesses::none()),
        "2^30",
        "256",
        "1073741824",
    );

    // 32736·256 = 8380416 ≤ 8380417, so the lower bound is not the reason.
    let lower_bound = 32_736u128 * 256;
    let modulus = 8_380_417u128;
    assert_eq!(lower_bound, 8_380_416);
    assert!(lower_bound <= modulus);
}

// ---------------------------------------------------------------------------
// C. Synthetic asymptotic positive, within the fragment
// ---------------------------------------------------------------------------

#[test]
fn c_synthetic_n_2_29_is_applicable_numerically_but_not_as_the_theorem() {
    let n = 1u128 << 29;
    let lower = 13 * n;
    let q = smallest_prime_at_least(lower);
    assert_eq!(n, 536_870_912);
    assert_eq!(lower, 6_979_321_856);
    assert_eq!(q, 6_979_321_901, "the smallest prime ≥ 13n");
    let root = isqrt_oracle(q);
    assert_eq!(root, 83_542, "isqrt(q)");
    assert!(is_prime_oracle(q), "q passes independent trial division");

    let subj = subject(&[("n", n), ("q", q)]);
    let witnesses = Witnesses::none()
        .with(3, Witness::Pow2Bound { m: 33 })
        .with(4, Witness::PrimeTrialDivision {
            bound: root as u64,
        });

    match check(&p01::mlkem_key_recovery_numeric(), &subj, &witnesses) {
        Verdict::Applicable { discharged } => {
            assert_eq!(discharged.len(), 5, "all five numeric hypotheses");
            assert!(discharged.iter().all(|check| check.kind != HypKind::Opaque));
        }
        other => panic!("numeric antecedent should be Applicable, got {other:?}"),
    }

    match check(
        &p01::mlkem_key_recovery_full().antecedent(),
        &subj,
        &witnesses,
    ) {
        Verdict::Unresolved {
            pending,
            discharged,
        } => {
            assert_eq!(discharged.len(), 5, "the numeric subset is discharged");
            assert_eq!(
                pending.len(),
                p01::mlkem_key_recovery_full().correspondence().len(),
                "exactly the correspondence obligations"
            );
            assert!(pending.iter().all(|check| check.kind == HypKind::Opaque));
            assert!(pending
                .iter()
                .any(|check| check.statement.contains("parameterSets")));
            // The conclusion is not a premise: it must not appear in the pending list.
            assert!(
                pending
                    .iter()
                    .all(|check| !check.statement.contains("SolvesAllInstancesButFraction")),
                "pending = {pending:?}"
            );
            assert!(pending
                .iter()
                .any(|check| check.statement.contains("keyRecovery")));
        }
        other => panic!("full antecedent should be Unresolved, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// D. Boundary strictness
// ---------------------------------------------------------------------------

#[test]
fn d_boundaries_are_inclusive_for_the_lower_bound_and_the_degree() {
    let n = 1u128 << 29;
    let lower = 13 * n;

    let lower_bound = single(Hypothesis::le(
        Expr::times(Expr::konst(13), Expr::var("n")),
        Expr::var("q"),
        p01::source_at(513),
    ));

    // q = 13n passes.
    match check(
        &lower_bound,
        &subject(&[("n", n), ("q", lower)]),
        &Witnesses::none(),
    ) {
        Verdict::Applicable { discharged } => assert_eq!(discharged.len(), 1),
        other => panic!("q = 13n should pass, got {other:?}"),
    }

    // q = 13n − 1 is a checked violation.
    match check(
        &lower_bound,
        &subject(&[("n", n), ("q", lower - 1)]),
        &Witnesses::none(),
    ) {
        Verdict::Inapplicable { violated, .. } => {
            assert_eq!(violated.len(), 1);
            assert_eq!(violated[0].kind, HypKind::Le);
            assert!(violated[0].detail.contains("false"));
        }
        other => panic!("q = 13n − 1 should be Inapplicable, got {other:?}"),
    }

    let degree = single(Hypothesis::ge(
        Expr::var("n"),
        Expr::pow2(Expr::konst(29)),
        p01::source_at(513),
    ));

    // n = 2^29 passes the degree bound.
    match check(
        &degree,
        &subject(&[("n", 1u128 << 29), ("q", 0)]),
        &Witnesses::none(),
    ) {
        Verdict::Applicable { discharged } => assert_eq!(discharged.len(), 1),
        other => panic!("n = 2^29 should pass, got {other:?}"),
    }

    // n = 2^29 − 1 violates it.
    match check(
        &degree,
        &subject(&[("n", (1u128 << 29) - 1), ("q", 0)]),
        &Witnesses::none(),
    ) {
        Verdict::Inapplicable { violated, .. } => {
            assert_eq!(violated.len(), 1);
            assert_eq!(violated[0].kind, HypKind::Ge);
            assert!(violated[0].detail.contains("536870911"));
        }
        other => panic!("n = 2^29 − 1 should be Inapplicable, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// E. 2^n is decided exactly on u128 operands
// ---------------------------------------------------------------------------

#[test]
fn e_pow2_le_is_decided_exactly_for_u128_operands() {
    let hypothesis = single(Hypothesis::pow2_le(
        Expr::var("q"),
        Expr::var("n"),
        p01::source_at(513),
    ));

    // 256 ≤ 2^8 discharges without a witness (the previous witness-only rule
    // could not discharge it).
    match check(
        &hypothesis,
        &subject(&[("q", 256), ("n", 8)]),
        &Witnesses::none(),
    ) {
        Verdict::Applicable { discharged } => {
            assert_eq!(discharged.len(), 1);
            assert!(discharged[0].detail.contains("exact"));
            assert!(discharged[0].detail.contains("256"));
        }
        other => panic!("256 ≤ 2^8 should discharge, got {other:?}"),
    }

    // 257 ≤ 2^8 is a checked violation, not pending. The witness is not needed
    // and cannot override the exact refutation because a counter-witness decides.
    for witnesses in [
        Witnesses::none(),
        Witnesses::none().with(0, Witness::Pow2Bound { m: 8 }),
    ] {
        match check(&hypothesis, &subject(&[("q", 257), ("n", 8)]), &witnesses) {
            Verdict::Inapplicable { violated, .. } => {
                assert_eq!(violated.len(), 1);
                assert_eq!(violated[0].kind, HypKind::Pow2Le);
                assert!(violated[0].detail.contains("257"));
                assert!(violated[0].detail.contains("256"));
                assert!(violated[0].detail.contains('>'));
            }
            other => panic!("257 ≤ 2^8 must be Inapplicable, got {other:?}"),
        }
    }

    // For n ≥ 128, every u128 q satisfies q ≤ 2^n (u128::MAX included).
    for exp in [128u128, 129, 200, u128::MAX] {
        match check(
            &hypothesis,
            &subject(&[("q", u128::MAX), ("n", exp)]),
            &Witnesses::none(),
        ) {
            Verdict::Applicable { discharged } => assert_eq!(discharged.len(), 1),
            other => panic!("u128::MAX ≤ 2^({exp}) should discharge, got {other:?}"),
        }
    }

    // The witness is now corroboration, not the decision procedure: the exact
    // rule discharges q ≤ 2^n on the synthetic case regardless of the witness.
    let n = 1u128 << 29;
    let q = 6_979_321_901u128;
    assert!(q > (1u128 << 32), "q does not fit below 2^32");
    let subj = subject(&[("q", q), ("n", n)]);
    let witness_cases = [
        Witnesses::none(),
        Witnesses::none().with(0, Witness::Pow2Bound { m: 33 }),
        Witnesses::none().with(0, Witness::Pow2Bound { m: 0 }),
    ];
    for witnesses in witness_cases {
        match check(&hypothesis, &subj, &witnesses) {
            Verdict::Applicable { discharged } => {
                assert_eq!(discharged.len(), 1);
                assert!(discharged[0].detail.contains("exact"));
            }
            other => panic!("the exact rule should decide q ≤ 2^n, got {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------
// F. Overflow honesty
// ---------------------------------------------------------------------------

#[test]
fn f_overflow_and_underflow_are_pending_not_wrapped() {
    // 2^200 does not fit in u128: pending, no wrap.
    let power = single(Hypothesis::le(
        Expr::pow2(Expr::konst(200)),
        Expr::konst(1),
        synthetic(0),
    ));
    match check(&power, &Subject::new(), &Witnesses::none()) {
        Verdict::Unresolved { pending, .. } => {
            assert_eq!(pending.len(), 1);
            assert!(
                pending[0].detail.contains("overflow"),
                "detail = {:?}",
                pending[0].detail
            );
        }
        other => panic!("2^200 must be pending, got {other:?}"),
    }

    // 13 * n overflows for n near u128::MAX: pending, no wrap.
    let product = single(Hypothesis::ge(
        Expr::times(Expr::konst(13), Expr::var("n")),
        Expr::konst(0),
        synthetic(1),
    ));
    match check(&product, &subject(&[("n", u128::MAX)]), &Witnesses::none()) {
        Verdict::Unresolved { pending, .. } => {
            assert_eq!(pending.len(), 1);
            assert!(
                pending[0].detail.contains("overflow"),
                "detail = {:?}",
                pending[0].detail
            );
        }
        other => panic!("13 * u128::MAX must be pending, got {other:?}"),
    }

    // Subtraction below zero is an underflow, not a wrap.
    let difference = single(Hypothesis::le(
        Expr::minus(Expr::konst(0), Expr::konst(1)),
        Expr::konst(0),
        synthetic(2),
    ));
    match check(&difference, &Subject::new(), &Witnesses::none()) {
        Verdict::Unresolved { pending, .. } => {
            assert_eq!(pending.len(), 1);
            assert!(
                pending[0].detail.contains("underflow"),
                "detail = {:?}",
                pending[0].detail
            );
        }
        other => panic!("0 − 1 must be pending, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// G. Mutation controls
// ---------------------------------------------------------------------------

#[test]
fn g1_flipping_the_degree_removes_the_deployed_violation() {
    let mut hypotheses = p01::mlkem_key_recovery_numeric().into_hypotheses();
    hypotheses[0] = Hypothesis::le(
        Expr::var("n"),
        Expr::pow2(Expr::konst(29)),
        p01::source_at(513),
    );
    let mutant =
        Antecedent::new("G1.flipped", hypotheses).expect("a five-hypothesis antecedent");

    match check(
        &mutant,
        &subject(&[("n", 256), ("q", 3329)]),
        &Witnesses::none(),
    ) {
        Verdict::Unresolved {
            pending,
            discharged,
        } => {
            // The degree is no longer violated; it is discharged as n ≤ 2^29.
            assert!(discharged
                .iter()
                .any(|check| check.kind == HypKind::Le && check.statement.contains("2^29")));
            // q ≤ 2^n is discharged exactly on this subject (n = 256 ≥ 128), so
            // only the witness-needing primality hypothesis remains pending.
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0].kind, HypKind::Prime);
        }
        other => panic!("flipped degree should be Unresolved, got {other:?}"),
    }
}

#[test]
fn g2_power_of_two_hypothesis_changes_the_verdict() {
    let n = 3u128 * (1u128 << 28);
    assert_eq!(n, 805_306_368);
    assert!(n >= (1u128 << 29), "the number is large enough");
    assert!(!n.is_power_of_two(), "3·2^28 is not a power of two");

    let q = smallest_prime_at_least(13 * n);
    assert_eq!(q, 10_468_982_791);
    let root = isqrt_oracle(q);
    assert_eq!(root, 102_318);
    let m = pow2_bound_for(q);
    assert_eq!(m, 34);

    let subj = subject(&[("n", n), ("q", q)]);
    let src = p01::source_at(513);

    let with_power_of_two = Antecedent::new(
        "G2.with",
        vec![
            Hypothesis::ge(Expr::var("n"), Expr::pow2(Expr::konst(29)), src.clone()),
            Hypothesis::is_power_of_two(Expr::var("n"), src.clone()),
            Hypothesis::le(
                Expr::times(Expr::konst(13), Expr::var("n")),
                Expr::var("q"),
                src.clone(),
            ),
            Hypothesis::pow2_le(Expr::var("q"), Expr::var("n"), src.clone()),
            Hypothesis::prime(Expr::var("q"), src.clone()),
        ],
    )
    .expect("non-empty");
    let witnesses_with = Witnesses::none()
        .with(3, Witness::Pow2Bound { m })
        .with(4, Witness::PrimeTrialDivision {
            bound: root as u64,
        });

    match check(&with_power_of_two, &subj, &witnesses_with) {
        Verdict::Inapplicable {
            violated,
            discharged,
        } => {
            assert_eq!(violated.len(), 1);
            assert_eq!(violated[0].kind, HypKind::IsPowerOfTwo);
            assert!(violated[0].statement.contains("power of two"));
            assert_eq!(discharged.len(), 4, "everything else is discharged");
        }
        other => panic!("with the power-of-two hypothesis should be Inapplicable, {other:?}"),
    }

    let without_power_of_two = Antecedent::new(
        "G2.without",
        vec![
            Hypothesis::ge(Expr::var("n"), Expr::pow2(Expr::konst(29)), src.clone()),
            Hypothesis::le(
                Expr::times(Expr::konst(13), Expr::var("n")),
                Expr::var("q"),
                src.clone(),
            ),
            Hypothesis::pow2_le(Expr::var("q"), Expr::var("n"), src.clone()),
            Hypothesis::prime(Expr::var("q"), src.clone()),
        ],
    )
    .expect("non-empty");
    let witnesses_without = Witnesses::none()
        .with(2, Witness::Pow2Bound { m })
        .with(3, Witness::PrimeTrialDivision {
            bound: root as u64,
        });

    match check(&without_power_of_two, &subj, &witnesses_without) {
        Verdict::Applicable { discharged } => assert_eq!(discharged.len(), 4),
        other => panic!("without the power-of-two hypothesis should be Applicable, {other:?}"),
    }
}

#[test]
fn g3_swapping_13n_for_32736n_makes_the_kem_profile_fail() {
    let n = 1u128 << 29;
    let q = 6_979_321_901u128;
    let root = isqrt_oracle(q);
    let src_kem = p01::source_at(513);
    let src_dsa = p01::source_at(542);

    let mutant = Antecedent::new(
        "G3.swapped",
        vec![
            Hypothesis::ge(Expr::var("n"), Expr::pow2(Expr::konst(29)), src_kem.clone()),
            Hypothesis::is_power_of_two(Expr::var("n"), src_kem.clone()),
            Hypothesis::le(
                Expr::times(Expr::konst(32_736), Expr::var("n")),
                Expr::var("q"),
                src_dsa,
            ),
            Hypothesis::pow2_le(Expr::var("q"), Expr::var("n"), src_kem.clone()),
            Hypothesis::prime(Expr::var("q"), src_kem),
        ],
    )
    .expect("non-empty");
    let witnesses = Witnesses::none()
        .with(3, Witness::Pow2Bound { m: 33 })
        .with(4, Witness::PrimeTrialDivision {
            bound: root as u64,
        });

    let expected_lhs = 32_736u128 * n;
    match check(&mutant, &subject(&[("n", n), ("q", q)]), &witnesses) {
        Verdict::Inapplicable {
            violated,
            discharged,
        } => {
            assert_eq!(violated.len(), 1);
            assert_eq!(violated[0].kind, HypKind::Le);
            assert!(violated[0].statement.contains("32736"));
            assert!(
                violated[0].detail.contains(&expected_lhs.to_string()),
                "detail = {:?}",
                violated[0].detail
            );
            assert!(violated[0].detail.contains(&q.to_string()));
            assert!(violated[0].detail.contains("false"));
            assert_eq!(discharged.len(), 4);
        }
        other => panic!("32736n should violate the KEM profile, got {other:?}"),
    }
}

#[test]
fn g4_using_the_message_threshold_2_30_at_n_2_29_violates_the_degree() {
    let n = 1u128 << 29;
    let q = 6_979_321_901u128;
    let root = isqrt_oracle(q);

    let mut hypotheses = p01::mlkem_key_recovery_numeric().into_hypotheses();
    hypotheses[0] = Hypothesis::ge(
        Expr::var("n"),
        Expr::pow2(Expr::konst(30)),
        p01::source_at(525),
    );
    let mutant = Antecedent::new("G4.threshold", hypotheses).expect("non-empty");
    let witnesses = Witnesses::none()
        .with(3, Witness::Pow2Bound { m: 33 })
        .with(4, Witness::PrimeTrialDivision {
            bound: root as u64,
        });

    match check(&mutant, &subject(&[("n", n), ("q", q)]), &witnesses) {
        Verdict::Inapplicable { violated, .. } => {
            assert_eq!(violated.len(), 1);
            assert_eq!(violated[0].kind, HypKind::Ge);
            assert!(violated[0].statement.contains("2^30"));
            assert!(violated[0].detail.contains("536870912"));
            assert!(violated[0].detail.contains("1073741824"));
            assert!(violated[0].detail.contains("false"));
        }
        other => panic!("2^29 against n ≥ 2^30 should be Inapplicable, got {other:?}"),
    }
}

#[test]
fn g5_replacing_prime_with_ne_still_reports_the_degree_precisely() {
    // On the ML-KEM deployed profile q = 3329, so Ne(q, 3329) is itself false;
    // both the degree and the replacement are reported, and the degree is named.
    let mut hypotheses = p01::mlkem_key_recovery_numeric().into_hypotheses();
    hypotheses[4] = Hypothesis::ne(Expr::var("q"), Expr::konst(3329), p01::source_at(513));
    let mutant = Antecedent::new("G5.mlkem", hypotheses).expect("non-empty");
    match check(
        &mutant,
        &subject(&[("n", 256), ("q", 3329)]),
        &Witnesses::none(),
    ) {
        Verdict::Inapplicable { violated, .. } => {
            assert!(violated
                .iter()
                .any(|v| v.kind == HypKind::Ge && v.statement.contains("2^29")));
            assert!(violated.iter().any(|v| v.kind == HypKind::Ne));
            assert_eq!(violated.len(), 2);
        }
        other => panic!("expected Inapplicable, got {other:?}"),
    }

    // On the ML-DSA deployed profile q = 8380417 ≠ 3329, so Ne(q, 3329) is
    // discharged and the degree is the sole, precisely reported violation.
    let mut hypotheses = p01::mldsa_key_recovery_numeric().into_hypotheses();
    hypotheses[4] = Hypothesis::ne(Expr::var("q"), Expr::konst(3329), p01::source_at(542));
    let mutant = Antecedent::new("G5.mldsa", hypotheses).expect("non-empty");
    match check(
        &mutant,
        &subject(&[("n", 256), ("q", 8_380_417)]),
        &Witnesses::none(),
    ) {
        Verdict::Inapplicable {
            violated,
            discharged,
        } => {
            assert_eq!(violated.len(), 1, "one checked violation is sufficient");
            assert_eq!(violated[0].kind, HypKind::Ge);
            assert!(violated[0].statement.contains("2^30"));
            assert!(discharged.iter().any(|check| check.kind == HypKind::Ne));
        }
        other => panic!("expected Inapplicable, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// H. Anti-vacuity / no caller authority
// ---------------------------------------------------------------------------

#[test]
fn h_opaque_only_is_unresolved_and_empty_is_refused() {
    let only_opaque = Antecedent::new(
        "H.opaque",
        vec![
            Hypothesis::opaque("p ∈ parameterSets", synthetic(0)),
            Hypothesis::opaque("∀ message", synthetic(1)),
        ],
    )
    .expect("non-empty");

    match check(
        &only_opaque,
        &subject(&[("n", 1), ("q", 2)]),
        &Witnesses::none(),
    ) {
        Verdict::Unresolved {
            pending,
            discharged,
        } => {
            assert_eq!(pending.len(), 2);
            assert!(pending.iter().all(|check| check.kind == HypKind::Opaque));
            assert!(discharged.is_empty());
        }
        other => panic!("opaque-only must be Unresolved, got {other:?}"),
    }

    // An empty antecedent is refused at construction, so it cannot be vacuously
    // applicable.
    assert_eq!(
        Antecedent::new("H.empty", Vec::new()).unwrap_err(),
        SchemaError::EmptyPremises
    );
    // There is no `Hypothesis` constructor taking a bool: the only way to a
    // discharged hypothesis is a checked comparison or a verified witness.
}

// ---------------------------------------------------------------------------
// I. Differential oracle
// ---------------------------------------------------------------------------

fn oracle_relation(
    subj: &Subject,
    hypothesis: Hypothesis,
    expected_kind: HypKind,
    expected: bool,
    label: &str,
) {
    match (expected, check(&single(hypothesis), subj, &Witnesses::none())) {
        (true, Verdict::Applicable { discharged }) => assert_eq!(discharged.len(), 1),
        (false, Verdict::Inapplicable { violated, .. }) => {
            assert_eq!(violated.len(), 1);
            assert_eq!(violated[0].kind, expected_kind, "{label}");
        }
        (expected, other) => panic!("{label}: expected {expected}, got {other:?}"),
    }
}

#[test]
fn i_differential_oracle_agrees_on_supported_hypotheses() {
    // Ge/Le/Eq/Ne/IsPowerOfTwo over n, q ∈ 0..=64. The truth values are
    // computed with explicit `i128` arithmetic, independently of the module's
    // checked `u128` evaluator.
    let mut relation_checks = 0usize;
    for n in 0i128..=64 {
        for q in 0i128..=64 {
            let subj = subject(&[("n", n as u128), ("q", q as u128)]);
            oracle_relation(
                &subj,
                Hypothesis::ge(Expr::var("n"), Expr::var("q"), synthetic(0)),
                HypKind::Ge,
                n >= q,
                "ge",
            );
            oracle_relation(
                &subj,
                Hypothesis::le(Expr::var("n"), Expr::var("q"), synthetic(1)),
                HypKind::Le,
                n <= q,
                "le",
            );
            oracle_relation(
                &subj,
                Hypothesis::eq(Expr::var("n"), Expr::var("q"), synthetic(2)),
                HypKind::Eq,
                n == q,
                "eq",
            );
            oracle_relation(
                &subj,
                Hypothesis::ne(Expr::var("n"), Expr::var("q"), synthetic(3)),
                HypKind::Ne,
                n != q,
                "ne",
            );
            oracle_relation(
                &subj,
                Hypothesis::is_power_of_two(Expr::var("n"), synthetic(4)),
                HypKind::IsPowerOfTwo,
                n != 0 && (n as u128).is_power_of_two(),
                "is_power_of_two",
            );
            relation_checks += 5;
        }
    }
    assert_eq!(relation_checks, 65 * 65 * 5);

    // Prime over q ∈ 0..=64, with the exact isqrt bound as witness.
    let mut prime_checks = 0usize;
    for q in 0u128..=64 {
        let subj = subject(&[("q", q)]);
        let witnesses = Witnesses::none().with(
            0,
            Witness::PrimeTrialDivision {
                bound: isqrt_oracle(q) as u64,
            },
        );
        let verdict = check(
            &single(Hypothesis::prime(Expr::var("q"), synthetic(5))),
            &subj,
            &witnesses,
        );
        match (is_prime_oracle(q), verdict) {
            (true, Verdict::Applicable { discharged }) => assert_eq!(discharged.len(), 1),
            (false, Verdict::Inapplicable { violated, .. }) => {
                assert_eq!(violated.len(), 1);
                assert_eq!(violated[0].kind, HypKind::Prime);
            }
            (expected, other) => panic!("prime q={q}: expected {expected}, got {other:?}"),
        }
        prime_checks += 1;
    }
    assert_eq!(prime_checks, 65);

    // Pow2Le is now an exact decision procedure on u128 operands: the verdict
    // must agree with `q ≤ 2^exp` for every q and exp in the domain, and the
    // witness (m) must not change it. This is sound and complete at both
    // boundaries.
    let mut pow2_checks = 0usize;
    for q in 0u128..=64 {
        for exp in 0u128..=7 {
            let expected = q <= (1u128 << exp);
            for m in 0u32..=7 {
                let subj = subject(&[("q", q), ("e", exp)]);
                let verdict = check(
                    &single(Hypothesis::pow2_le(
                        Expr::var("q"),
                        Expr::var("e"),
                        synthetic(6),
                    )),
                    &subj,
                    &Witnesses::none().with(0, Witness::Pow2Bound { m }),
                );
                match (expected, verdict) {
                    (true, Verdict::Applicable { discharged }) => {
                        assert_eq!(discharged.len(), 1);
                    }
                    (false, Verdict::Inapplicable { violated, .. }) => {
                        assert_eq!(violated.len(), 1);
                        assert_eq!(violated[0].kind, HypKind::Pow2Le);
                    }
                    (expected, other) => panic!(
                        "Pow2Le exact decision disagreed: q={q} exp={exp} m={m} \
                         expected {expected}, got {other:?}"
                    ),
                }
                pow2_checks += 1;
            }
        }
    }
    assert_eq!(pow2_checks, 65 * 8 * 8);
}

// ---------------------------------------------------------------------------
// L. Theorem structure: the conclusion is not a hypothesis
// ---------------------------------------------------------------------------

#[test]
fn l_theorem_separates_hypotheses_from_the_conclusion() {
    let theorem = p01::mlkem_key_recovery_full();
    let conclusion = &theorem.conclusion().statement;
    assert!(
        conclusion.contains("SolvesAllInstancesButFraction"),
        "conclusion = {conclusion:?}"
    );

    // The conclusion appears in NO logical hypothesis and in no checkable
    // antecedent hypothesis (including the correspondence projection).
    assert!(
        theorem
            .hypotheses()
            .iter()
            .all(|h| !h.kind.render().contains("SolvesAllInstancesButFraction")),
        "the conclusion must not be a logical hypothesis"
    );
    let antecedent = theorem.antecedent();
    assert!(
        antecedent
            .hypotheses()
            .iter()
            .all(|h| !h.kind.render().contains("SolvesAllInstancesButFraction")),
        "the conclusion must not be in the checkable antecedent"
    );

    // The variables and validation requirements are recorded separately.
    for name in ["program", "c", "p", "n", "q"] {
        assert!(
            theorem.variables().iter().any(|v| v.name == name),
            "missing quantified variable {name}"
        );
    }
    assert!(!theorem.validation().is_empty(), "validation must be open");
    assert!(theorem
        .correspondence()
        .iter()
        .any(|c| c.statement.contains("parameterSets")));

    // On the synthetic subject the pending list is ONLY the correspondence
    // obligations; the five numeric hypotheses discharge.
    let n = 1u128 << 29;
    let q = smallest_prime_at_least(13 * n);
    let subj = subject(&[("n", n), ("q", q)]);
    let witnesses = Witnesses::none().with(
        4,
        Witness::PrimeTrialDivision {
            bound: isqrt_oracle(q) as u64,
        },
    );
    match check(&antecedent, &subj, &witnesses) {
        Verdict::Unresolved {
            pending,
            discharged,
        } => {
            assert_eq!(discharged.len(), 5, "the numeric hypotheses");
            assert_eq!(pending.len(), theorem.correspondence().len());
            assert_eq!(pending.len(), 2);
            assert!(pending.iter().all(|check| check.kind == HypKind::Opaque));
            assert!(pending
                .iter()
                .any(|check| check.statement.contains("parameterSets")));
            assert!(pending
                .iter()
                .any(|check| check.statement.contains("keyRecovery")));
            assert!(
                pending
                    .iter()
                    .all(|check| !check.statement.contains("SolvesAllInstancesButFraction")),
                "pending = {pending:?}"
            );
        }
        other => panic!("full theorem should be Unresolved, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Machine-produced verdict table (evidence for the receipt)
// ---------------------------------------------------------------------------

fn responsible(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Applicable { discharged } => {
            format!("Applicable; {} discharged", discharged.len())
        }
        Verdict::Inapplicable {
            violated,
            discharged,
        } => format!(
            "Inapplicable; violated: {}; {} discharged",
            violated
                .iter()
                .map(|violation| format!("{} [{}]", violation.statement, violation.source))
                .collect::<Vec<_>>()
                .join(" | "),
            discharged.len()
        ),
        Verdict::Unresolved { pending, discharged } => format!(
            "Unresolved; pending: {}; {} discharged",
            pending
                .iter()
                .map(|check| format!("{} [{}]", check.statement, check.source))
                .collect::<Vec<_>>()
                .join(" | "),
            discharged.len()
        ),
        Verdict::Unsupported { reason } => format!("Unsupported: {reason}"),
    }
}

#[test]
fn report_verdict_table() {
    let n = 1u128 << 29;
    let q = smallest_prime_at_least(13 * n);
    let witnesses = Witnesses::none()
        .with(3, Witness::Pow2Bound { m: 33 })
        .with(4, Witness::PrimeTrialDivision {
            bound: isqrt_oracle(q) as u64,
        });

    let mlkem = subject(&[("n", 256), ("q", 3329)]);
    let mldsa = subject(&[("n", 256), ("q", 8_380_417)]);
    let synthetic = subject(&[("n", n), ("q", q)]);

    let rows = [
        (
            "ML-KEM deployed (n=256, q=3329)",
            "Full",
            check(
                &p01::mlkem_key_recovery_full().antecedent(),
                &mlkem,
                &Witnesses::none(),
            ),
        ),
        (
            "ML-KEM deployed (n=256, q=3329)",
            "Numeric",
            check(
                &p01::mlkem_key_recovery_numeric(),
                &mlkem,
                &Witnesses::none(),
            ),
        ),
        (
            "ML-DSA deployed (n=256, q=8380417)",
            "Full",
            check(
                &p01::mldsa_key_recovery_full().antecedent(),
                &mldsa,
                &Witnesses::none(),
            ),
        ),
        (
            "ML-DSA deployed (n=256, q=8380417)",
            "Numeric",
            check(
                &p01::mldsa_key_recovery_numeric(),
                &mldsa,
                &Witnesses::none(),
            ),
        ),
        (
            "synthetic (n=2^29, q=smallest prime >= 13n)",
            "Full",
            check(
                &p01::mlkem_key_recovery_full().antecedent(),
                &synthetic,
                &witnesses,
            ),
        ),
        (
            "synthetic (n=2^29, q=smallest prime >= 13n)",
            "Numeric",
            check(
                &p01::mlkem_key_recovery_numeric(),
                &synthetic,
                &witnesses,
            ),
        ),
    ];

    for (scenario, profile, verdict) in &rows {
        println!("{scenario}\t{profile}\t{}", responsible(verdict));
    }

    assert!(matches!(rows[0].2, Verdict::Inapplicable { .. }));
    assert!(matches!(rows[1].2, Verdict::Inapplicable { .. }));
    assert!(matches!(rows[2].2, Verdict::Inapplicable { .. }));
    assert!(matches!(rows[3].2, Verdict::Inapplicable { .. }));
    assert!(matches!(rows[4].2, Verdict::Unresolved { .. }));
    assert!(matches!(rows[5].2, Verdict::Applicable { .. }));
}

// ---------------------------------------------------------------------------
// J. JSON round-trip
// ---------------------------------------------------------------------------

#[test]
fn j_verdicts_and_mechanisms_round_trip_through_json() {
    // An Inapplicable verdict.
    let verdict = check(
        &p01::mlkem_key_recovery_full().antecedent(),
        &subject(&[("n", 256), ("q", 3329)]),
        &Witnesses::none(),
    );
    let decoded = Verdict::from_json(
        &parse(encode(&verdict.to_json()).as_bytes()).expect("verdict JSON parses"),
    )
    .expect("verdict decodes");
    assert_eq!(verdict, decoded);

    // An Applicable verdict (including witness-derived details).
    let n = 1u128 << 29;
    let q = 6_979_321_901u128;
    let witnesses = Witnesses::none()
        .with(3, Witness::Pow2Bound { m: 33 })
        .with(4, Witness::PrimeTrialDivision {
            bound: isqrt_oracle(q) as u64,
        });
    let applicable = check(
        &p01::mlkem_key_recovery_numeric(),
        &subject(&[("n", n), ("q", q)]),
        &witnesses,
    );
    assert!(matches!(applicable, Verdict::Applicable { .. }));
    let decoded = Verdict::from_json(
        &parse(encode(&applicable.to_json()).as_bytes()).expect("verdict JSON parses"),
    )
    .expect("verdict decodes");
    assert_eq!(applicable, decoded);

    // A Mechanism produced by `to_mechanism`.
    let mechanism = to_mechanism(&p01::mlkem_key_recovery_full().antecedent())
        .expect("non-empty antecedent converts");
    assert!(mechanism
        .applicability
        .limitations
        .iter()
        .any(|limitation| limitation.contains("UNREPRESENTED")));
    let decoded = Mechanism::from_json(
        &parse(encode(&mechanism.to_json()).as_bytes()).expect("mechanism JSON parses"),
    )
    .expect("mechanism decodes");
    assert_eq!(mechanism, decoded);
}

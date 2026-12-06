//! T11.40.4 — solver completeness and the recorded solve path.
//!
//! The greedy triangular solver in `inverse.rs` is a fast path, not a
//! completeness claim.  These tests pin the complete solver:
//!
//! * the canonical integer counterexample `[2a+b, a] ⊇ a+b` is solved where
//!   greedy fails;
//! * a separating functional proves a genuine inconsistency;
//! * an inexact division is an unsupported algebraic shape, never
//!   inconsistency;
//! * the report records which path produced the outcome;
//! * the result is deterministic;
//! * budget exhaustion is its own outcome.
//!
//! Everything is exact `BasePoly`/`ExactInt` arithmetic; `B = 2^64` is the limb
//! base and is only mentioned where a positional coefficient would need it.

use tekmerion::tools::arith_derive::{
    solve_complete, BasePoly, ExactInt, LinearEquation, Monomial, Quantity, SearchBudget,
    SolvePath, SolveStatus,
};

fn q(name: &str) -> Quantity {
    Quantity::value(name)
}

/// Build the linear form `Σ coefficient * quantity` from `(name, coefficient)`
/// pairs.
fn equation(terms: &[(&str, i64)]) -> LinearEquation {
    let mut form = LinearEquation::zero();
    for (name, coefficient) in terms {
        form.add_term(q(name), BasePoly::constant(*coefficient));
    }
    form
}

fn replay(columns: &[LinearEquation], coefficients: &[BasePoly]) -> LinearEquation {
    let mut combined = LinearEquation::zero();
    for (column, coefficient) in columns.iter().zip(coefficients) {
        combined = combined.add(&column.scale(coefficient));
    }
    combined
}

fn unlimited() -> SearchBudget {
    SearchBudget::unlimited()
}

// 1. The documented counterexample: greedy eliminates `b` first, then fails on
// `-1 / 2`; fraction-free elimination finds `λ = (1, -1)` exactly.
#[test]
fn the_greedy_path_fails_but_the_complete_solver_finds_the_integer_solution() {
    let columns = vec![equation(&[("a", 2), ("b", 1)]), equation(&[("a", 1)])];
    let target = equation(&[("a", 1), ("b", 1)]);

    let report = solve_complete(&target, &columns, &unlimited());
    assert_eq!(
        report.status,
        SolveStatus::Solved,
        "the complete solver finds the integer solution"
    );
    assert_eq!(
        report.path,
        SolvePath::GreedyThenBareiss,
        "greedy alone does not solve this system"
    );
    assert_ne!(
        report.path,
        SolvePath::Greedy,
        "the greedy fast path fails on the counterexample"
    );
    assert_eq!(
        report.coefficients,
        vec![BasePoly::constant(1), BasePoly::constant(-1)],
        "λ = (1, -1)"
    );

    // The coefficients are exact integers, not rendered text.
    assert_eq!(
        report.coefficients[0].as_constant(),
        Some(ExactInt::from_i64(1))
    );
    assert_eq!(
        report.coefficients[1].as_constant(),
        Some(ExactInt::from_i64(-1))
    );

    // The replay is exact: 1*(2a+b) + (-1)*a = a + b.
    let combined = replay(&columns, &report.coefficients);
    assert!(
        combined.same_as(&target),
        "the solver's combination must be exactly the target"
    );
    assert_eq!(combined.coefficient(&q("a")), Some(&BasePoly::constant(1)));
    assert_eq!(combined.coefficient(&q("b")), Some(&BasePoly::constant(1)));
}

// 2. A monomial present in the target and absent from every column admits the
// unit separating functional `y = e_b`, which proves inconsistency.
#[test]
fn a_separating_functional_proves_inconsistency() {
    let columns = vec![equation(&[("a", 1)])];
    let target = equation(&[("b", 1)]);

    let report = solve_complete(&target, &columns, &unlimited());
    assert_eq!(report.status, SolveStatus::ProvenInconsistent);

    let certificate = report
        .certificate
        .as_ref()
        .expect("ProvenInconsistent always carries a certificate");
    certificate
        .check()
        .expect("the separating functional checks");

    // y weights `b` at 1 and `a` at 0.
    assert_eq!(certificate.functional.len(), 1);
    assert_eq!(certificate.functional[0].0, Monomial::of(q("b")));
    assert_eq!(certificate.functional[0].1, BasePoly::constant(1));

    // yᵀ column = 0 for the only column, and yᵀ q ≠ 0.
    assert!(certificate.on_columns.iter().all(LinearEquation::is_zero));
    assert!(!certificate.on_target.is_zero(), "yᵀq must be nonzero");
    assert_eq!(
        certificate.on_target.coefficient_of(&Monomial::of(q("b"))),
        Some(&BasePoly::constant(1)),
        "yᵀq is exactly 1 on b"
    );
}

// 3. `2a = a` has no polynomial solution (λ = 1/2), but nothing separates `a`
// from the column `2a`.  Inexact division is a shape limitation, never
// inconsistency.
#[test]
fn a_heuristic_failure_is_not_reported_as_inconsistency() {
    let columns = vec![equation(&[("a", 2)])];
    let target = equation(&[("a", 1)]);

    let report = solve_complete(&target, &columns, &unlimited());
    assert!(
        matches!(
            report.status,
            SolveStatus::SearchExhausted | SolveStatus::UnsupportedAlgebraicShape
        ),
        "an inexact division is not a proof of inconsistency: {:?}",
        report.status
    );
    assert_ne!(report.status, SolveStatus::ProvenInconsistent);
    assert!(report.certificate.is_none());
}

// 4. The report records which path produced the outcome.
#[test]
fn the_path_is_recorded_for_each_outcome() {
    let greedy_columns = vec![equation(&[("a", 1)])];
    let greedy_target = equation(&[("a", 1)]);
    let greedy = solve_complete(&greedy_target, &greedy_columns, &unlimited());
    assert_eq!(greedy.status, SolveStatus::Solved);
    assert_eq!(greedy.path, SolvePath::Greedy);

    let bareiss_columns = vec![equation(&[("a", 2), ("b", 1)]), equation(&[("a", 1)])];
    let bareiss_target = equation(&[("a", 1), ("b", 1)]);
    let bareiss = solve_complete(&bareiss_target, &bareiss_columns, &unlimited());
    assert_eq!(bareiss.status, SolveStatus::Solved);
    assert_eq!(bareiss.path, SolvePath::GreedyThenBareiss);
}

// 5. The solver is deterministic: identical inputs give identical reports.
#[test]
fn the_solver_is_deterministic() {
    let columns = vec![equation(&[("a", 2), ("b", 1)]), equation(&[("a", 1)])];
    let target = equation(&[("a", 1), ("b", 1)]);

    let first = solve_complete(&target, &columns, &unlimited());
    let second = solve_complete(&target, &columns, &unlimited());
    assert_eq!(first.status, second.status);
    assert_eq!(first.path, second.path);
    assert_eq!(first.coefficients, second.coefficients);
    assert_eq!(first.steps, second.steps);
}

// 6. Budget exhaustion is distinct from search exhaustion.
#[test]
fn budget_exhaustion_is_its_own_outcome() {
    let columns = vec![equation(&[("a", 2), ("b", 1)]), equation(&[("a", 1)])];
    let target = equation(&[("a", 1), ("b", 1)]);

    let report = solve_complete(&target, &columns, &SearchBudget::new(0));
    assert_eq!(
        report.status,
        SolveStatus::BudgetExhausted,
        "a zero budget admits no elimination"
    );
    assert_ne!(report.status, SolveStatus::SearchExhausted);
}

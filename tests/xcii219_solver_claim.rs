//! T11.42.8 — the solver's completeness claim is qualified.
//!
//! `solve_complete` sets free variables to zero during back-substitution, so it
//! is an exact solver with a stronger elimination fallback and certified
//! inconsistency detection, **not** a complete decision procedure over arbitrary
//! `Z[B]` systems. The canonical witness is `2x + y = 1`: zeroing the free `y`
//! gives `x = 1/2`, although `x = 0, y = 1` is an exact integer solution.
//!
//! These tests record the actual `2x + y = 1` outcome and require the
//! qualification to be present in the solver's documentation.

use tekmerion::tools::arith_derive::{
    solve_complete, BasePoly, LinearEquation, Quantity, SearchBudget, SolvePath, SolveStatus,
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

// `target = m`, columns `[2m, m]`: the coefficients satisfy `2x + y = 1`.
// Zeroing the free variable `y` picks `x = 1/2`, which is not integral, so the
// solver refuses the shape even though `x = 0, y = 1` exists.
#[test]
fn the_free_variable_zeroing_misses_an_integral_solution() {
    let columns = vec![equation(&[("m", 2)]), equation(&[("m", 1)])];
    let target = equation(&[("m", 1)]);

    let report = solve_complete(&target, &columns, &SearchBudget::unlimited());
    eprintln!(
        "SOLVER_2X_PLUS_Y status={:?} path={:?} coefficients={:?} steps={}",
        report.status, report.path, report.coefficients, report.steps
    );

    // Recorded outcome on commit 587a6f3 (XCII.219): the zeroed representative
    // `x = 1/2` is refused as an unsupported shape, not returned as a solution.
    assert_eq!(
        report.status,
        SolveStatus::UnsupportedAlgebraicShape,
        "the zeroed representative `x = 1/2` is refused as an unsupported shape"
    );
    assert_eq!(report.path, SolvePath::GreedyThenBareiss);
    assert!(report.coefficients.is_empty(), "no coefficients on refusal");
    assert!(
        report.certificate.is_none(),
        "a shape refusal is not an inconsistency certificate"
    );

    // The integer solution exists and replays exactly: `2*0 + 1*1 = 1`.
    let integer = vec![BasePoly::constant(0), BasePoly::constant(1)];
    assert!(
        replay(&columns, &integer).same_as(&target),
        "x = 0, y = 1 is an exact integer solution"
    );
}

// The qualification is part of the module documentation and the `solve_complete`
// documentation; a doc-string check is acceptable for this claim.
#[test]
fn the_documentation_carries_the_completeness_qualification() {
    let source = include_str!("../src/tools/arith_derive/solve.rs");
    for needle in [
        "not complete over arbitrary `Z[B]`",
        "2x + y = 1",
        "sets every free variable to zero",
        "certified inconsistency detection",
    ] {
        assert!(
            source.contains(needle),
            "the solver documentation must carry `{needle}`"
        );
    }
}

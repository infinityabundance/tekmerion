//! An exact solver for `target = Σ_j λ_j column_j` over `Z[B]`, with a stronger
//! fraction-free elimination fallback and certified inconsistency detection.
//!
//! The greedy triangular elimination in [`super::inverse::solve_exact_bounded`]
//! is fast, but its *selection* is a heuristic: it picks the monomial with the
//! fewest providers and the first such provider, and it refuses the run as soon
//! as an exact division fails.  That refusal is a statement about the heuristic,
//! not about the linear system.  The canonical counterexample is
//!
//! ```text
//! columns:  E1 = 2a + b,  E2 = a
//! target:   q  = a + b
//! solution: λ = (1, -1)
//! ```
//!
//! Greedy eliminates `b` (provider `E1`, factor `1`), leaving `-a`, then divides
//! `-1` by the coefficient `2` of `a` in `E1`.  `-1/2` is not a polynomial in
//! `Z[B]`-style integral arithmetic, so greedy reports `NoSolution` even though
//! `1*(2a+b) + (-1)*a = a + b`.
//!
//! [`solve_complete`] keeps that greedy run as a fast path and, when it fails,
//! performs **fraction-free (Bareiss) elimination** over `Z[B]`.  Every
//! elimination step checks that the division by the previous pivot is exact; a
//! failed division makes the path
//! [`SolveStatus::UnsupportedAlgebraicShape`], never
//! [`SolveStatus::ProvenInconsistent`].  A solved system is replayed
//! (`Σ_j λ_j column_j` must be `same_as` the target) before it is reported.
//!
//! # Completeness is scoped to the admitted shape
//!
//! Despite the elimination fallback this is **not** a complete decision
//! procedure over arbitrary systems in `Z[B]`.  The fraction-free path recovers
//! a particular solution by back-substitution and **sets every free variable to zero**
//! (`solve_bareiss`).  If that representative is not integral, the exact
//! division fails and the run is [`SolveStatus::UnsupportedAlgebraicShape`],
//! even when a different integral solution exists.  The canonical witness is the
//! single integer equation
//!
//! ```text
//! 2x + y = 1
//! ```
//!
//! Zeroing the free variable `y` gives `x = 1/2`, so the solver refuses the
//! shape, although `x = 0, y = 1` is an exact integer solution.  The solver is
//! therefore best described as an **exact solver with a stronger elimination
//! fallback and certified inconsistency detection**: complete on the admitted
//! shape, but **not complete over arbitrary `Z[B]` systems**.  Its refusal
//! classifications leave room for exactly this gap — an inexact division is
//! [`SolveStatus::UnsupportedAlgebraicShape`], and a search that finds neither a
//! solution nor a checking certificate is [`SolveStatus::SearchExhausted`].
//!
//! # Inconsistency versus heuristic failure
//!
//! A heuristic failure is never reported as non-existence.  The solver reports
//! [`SolveStatus::ProvenInconsistent`] only when it can exhibit an
//! [`ObstructionCertificate`] that checks.  A list of missing variable names is
//! **not** an obstruction certificate: it names what the basis did not cover,
//! not a functional that separates the target from the columns.
//!
//! # The separating functional
//!
//! The certificate records a functional `y` (a weight per monomial) together
//! with the exact weighted columns and the exact weighted target.  With
//! `y = e_m` (unit weight on the monomial `m`) the certificate says: every
//! column vanishes at `m`, while the target does not.  Then for any `λ` the
//! `m`-coefficient of `q = Σ_j λ_j column_j` would be zero, contradicting the
//! recorded nonzero target coefficient.  This is the only construction emitted
//! here; when it does not exist the solver returns
//! [`SolveStatus::SearchExhausted`] rather than claiming inconsistency.

use std::collections::BTreeSet;

use super::expr::{Base, BasePoly, LinearEquation, Monomial};
use super::inverse::{solve_exact_bounded_with_steps, SearchBudget, SolveOutcome};
use crate::tools::construction_context::{CacheCapability, ConstructionContext, ContextRefusal};

/// The typed status of a complete solve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveStatus {
    /// An exact polynomial solution was found and replayed.
    Solved,
    /// The system is inconsistent, with a checking [`ObstructionCertificate`].
    ProvenInconsistent,
    /// An inexact division blocked fraction-free elimination.  This is a
    /// statement about the admitted algebraic shape, not about existence.
    UnsupportedAlgebraicShape,
    /// Both paths ran; no solution and no certificate was produced.
    SearchExhausted,
    /// The step budget ran out before a conclusion.
    BudgetExhausted,
}

/// Which path produced (or last ran for) a [`SolveReport`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolvePath {
    /// Only the greedy fast path ran and it solved the system.
    Greedy,
    /// Fraction-free (Bareiss) elimination was required.
    Bareiss,
    /// Greedy ran first and failed; Bareiss then produced the outcome.
    GreedyThenBareiss,
    /// The exact rational linear-certificate finder
    /// ([`super::linear_certificate::find_certificate_with_budgets`]) produced
    /// the coefficients.  [`solve_complete`] itself never returns this path; a
    /// caller that delegates to the finder records it on the report it builds.
    LinearCertificate,
}

/// A separating-functional obstruction certificate.
///
/// `functional` is the functional `y`, a weight per monomial.  `on_columns[j]`
/// is the weighted column `Σ_m y_m c_j[m] · m`, which must vanish
/// coefficient-wise.  `on_target` is the weighted target `Σ_m y_m q[m] · m`,
/// which must not vanish.  For a unit functional `y = e_m` this is exactly the
/// statement that `m` is absent from every column and present in the target.
///
/// A list of missing variable names is **not** this certificate: it does not
/// exhibit a functional and does not prove that the target is outside the span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObstructionCertificate {
    /// `y`, as an exact polynomial weight per monomial (nonzero entries only).
    pub functional: Vec<(Monomial, BasePoly)>,
    /// Each weighted column `yᵀ column_j`, which must be zero.
    pub on_columns: Vec<LinearEquation>,
    /// The weighted target `yᵀ q`, which must be nonzero.
    pub on_target: LinearEquation,
}

impl ObstructionCertificate {
    /// Verify the certificate from its own data: the functional is nontrivial,
    /// every weighted column vanishes, and the weighted target does not.
    pub fn check(&self) -> Result<(), String> {
        let support: BTreeSet<Monomial> = self
            .functional
            .iter()
            .filter(|(_, weight)| !weight.is_zero())
            .map(|(monomial, _)| monomial.clone())
            .collect();
        if support.is_empty() {
            return Err("the separating functional is identically zero".to_string());
        }
        for (index, equation) in self.on_columns.iter().enumerate() {
            if !equation.is_zero() {
                return Err(format!("yᵀ column_{index} is not zero"));
            }
        }
        if self.on_target.is_zero() {
            return Err("yᵀ q is zero".to_string());
        }
        // The weighted target can only carry monomials the functional weights.
        for (monomial, _) in self.on_target.terms() {
            if !support.contains(monomial) {
                return Err(format!(
                    "yᵀ q carries the unweighted monomial `{}`",
                    monomial.render()
                ));
            }
        }
        Ok(())
    }
}

/// The full result of a complete solve, including the path that produced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolveReport {
    pub status: SolveStatus,
    pub path: SolvePath,
    /// The solution, empty unless `status == Solved`.
    pub coefficients: Vec<BasePoly>,
    /// The obstruction certificate, present only for `ProvenInconsistent`.
    pub certificate: Option<ObstructionCertificate>,
    /// The number of elimination steps the reported path took.
    pub steps: usize,
}

impl SolveReport {
    fn simple(status: SolveStatus, path: SolvePath, steps: usize) -> SolveReport {
        SolveReport {
            status,
            path,
            coefficients: Vec::new(),
            certificate: None,
            steps,
        }
    }

    /// The report for a run that was refused before any solve was attempted.
    pub(super) fn not_attempted() -> SolveReport {
        SolveReport::simple(SolveStatus::SearchExhausted, SolvePath::Greedy, 0)
    }
}

/// Solve `target = Σ_j λ_j column_j` exactly over `Z[B]`.
///
/// Greedy elimination is tried first.  If it does not solve the system,
/// fraction-free elimination runs.  The returned [`SolveReport`] records which
/// path produced the outcome, the exact coefficients on success, and an
/// obstruction certificate when (and only when) the system is proven
/// inconsistent.
///
/// This is an exact solver, not a complete decision procedure for arbitrary
/// `Z[B]` systems: fraction-free back-substitution sets free variables to zero,
/// so a non-integral particular representative is reported as
/// [`SolveStatus::UnsupportedAlgebraicShape`] even when an integral solution
/// exists (see the module example `2x + y = 1`).
pub fn solve_complete(
    target: &LinearEquation,
    columns: &[LinearEquation],
    budget: &SearchBudget,
) -> SolveReport {
    let mut context = ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve]);
    match solve_complete_in_context(&mut context, target, columns, budget) {
        Ok(report) => report,
        Err(_) => solve_complete_core(target, columns, budget),
    }
}

/// Canonical rendering of a linear equation, independent of insertion order.
fn equation_canonical(equation: &LinearEquation) -> String {
    let mut terms: Vec<String> = equation
        .canonical_monomials()
        .iter()
        .map(|(monomial, coefficient)| {
            format!("{}*{}", coefficient.render(Base::Symbol), monomial.render())
        })
        .collect();
    terms.sort();
    if terms.is_empty() {
        "0".to_string()
    } else {
        terms.join("+")
    }
}

/// Solve through a caller-owned [`ConstructionContext`] (T11.118.16).
///
/// The context must permit [`CacheCapability::AdaptiveExactSolve`]; a missing
/// capability is a typed `ConstructionCapabilityRefused` and no solve runs.
/// On success the solver records the canonical target/column semantics, the
/// exact counts and step count in the exact workspace, a target/columns/result
/// dependency chain, and the run's residual obligation (discharged for a
/// replayed solution, residual for an unsupported/exhausted outcome).  No atom
/// name or target literal is special-cased.
pub fn solve_complete_in_context(
    context: &mut ConstructionContext,
    target: &LinearEquation,
    columns: &[LinearEquation],
    budget: &SearchBudget,
) -> Result<SolveReport, ContextRefusal> {
    context.require_capability(CacheCapability::AdaptiveExactSolve, "adaptive-exact-solver")?;
    let target_text = equation_canonical(target);
    let target_digest = crate::tools::construction_context::sha256_hex(target_text.as_bytes());
    let mut columns_text = String::new();
    for (index, column) in columns.iter().enumerate() {
        columns_text.push_str(&format!("column[{index}]={}\n", equation_canonical(column)));
    }
    let columns_digest = crate::tools::construction_context::sha256_hex(columns_text.as_bytes());
    context.record_semantics(&format!("solve.target:{target_digest}"), &target_text)?;
    context.record_semantics(&format!("solve.columns:{columns_digest}"), &columns_text)?;
    let instance = format!("{target_digest}:{columns_digest}");
    context.record_exact_int(
        &format!("solve.column_count:{instance}"),
        columns.len() as i128,
    )?;
    context.record_exact_int(
        &format!("solve.target_terms:{instance}"),
        target.terms().len() as i128,
    )?;
    context.record_exact_int(
        &format!("solve.budget_max_steps:{instance}"),
        budget.max_steps as i128,
    )?;
    let target_node = format!("solve:target:{target_digest}");
    let columns_node = format!("solve:columns:{columns_digest}");
    context.record_dependency(&target_node, "linear-target", &target_digest, &[])?;
    context.record_dependency(&columns_node, "linear-columns", &columns_digest, &[])?;
    let report = solve_complete_core(target, columns, budget);
    let status_token = match report.status {
        SolveStatus::Solved => "solved",
        SolveStatus::UnsupportedAlgebraicShape => "unsupported-algebraic-shape",
        SolveStatus::ProvenInconsistent => "proven-inconsistent",
        SolveStatus::BudgetExhausted => "budget-exhausted",
        SolveStatus::SearchExhausted => "search-exhausted",
    };
    let path_token = match report.path {
        SolvePath::Greedy => "greedy",
        SolvePath::Bareiss => "bareiss",
        SolvePath::GreedyThenBareiss => "greedy-then-bareiss",
        SolvePath::LinearCertificate => "linear-certificate",
    };
    let mut result_text = format!(
        "status={status_token};path={path_token};steps={};coefficients={}",
        report.steps,
        report.coefficients.len()
    );
    for (index, coefficient) in report.coefficients.iter().enumerate() {
        result_text.push_str(&format!(
            ";coefficient[{index}]={}",
            coefficient.render(Base::Symbol)
        ));
    }
    if let Some(certificate) = &report.certificate {
        result_text.push_str(&format!(
            ";certificate_functional_terms={}",
            certificate.functional.len()
        ));
    }
    let result_digest = crate::tools::construction_context::sha256_hex(result_text.as_bytes());
    context.record_semantics(&format!("solve.result:{result_digest}"), &result_text)?;
    context.record_exact_int(
        &format!("solve.steps:{result_digest}"),
        report.steps as i128,
    )?;
    context.record_exact_int(
        &format!("solve.coefficients:{result_digest}"),
        report.coefficients.len() as i128,
    )?;
    let result_node = format!("solve:result:{result_digest}");
    context.record_dependency(
        &result_node,
        "exact-solve-result",
        &result_digest,
        &[&target_node, &columns_node],
    )?;
    let run_index = context.residual_state().entries().len();
    let residual_key = format!("solve:run:{result_digest}:{run_index}");
    context.open_residual(
        &residual_key,
        "exact-solve-result",
        &format!("status={status_token}"),
    )?;
    match report.status {
        SolveStatus::Solved | SolveStatus::ProvenInconsistent => {
            context.discharge_residual(&residual_key, &format!("status={status_token}"))?;
        }
        _ => {
            context.mark_residual(&residual_key, &format!("status={status_token}"))?;
        }
    }
    Ok(report)
}

fn solve_complete_core(
    target: &LinearEquation,
    columns: &[LinearEquation],
    budget: &SearchBudget,
) -> SolveReport {
    let (greedy, greedy_steps) = solve_exact_bounded_with_steps(target, columns, budget);
    if let SolveOutcome::Solved(coefficients) = greedy {
        return SolveReport {
            status: SolveStatus::Solved,
            path: SolvePath::Greedy,
            coefficients,
            certificate: None,
            steps: greedy_steps,
        };
    }

    let (bareiss, steps) = solve_bareiss(target, columns, budget);
    match bareiss {
        BareissOutcome::Solved(coefficients) => SolveReport {
            status: SolveStatus::Solved,
            path: SolvePath::GreedyThenBareiss,
            coefficients,
            certificate: None,
            steps,
        },
        BareissOutcome::Inconsistent => match separating_functional(target, columns) {
            Some(certificate) if certificate.check().is_ok() => SolveReport {
                status: SolveStatus::ProvenInconsistent,
                path: SolvePath::GreedyThenBareiss,
                coefficients: Vec::new(),
                certificate: Some(certificate),
                steps,
            },
            _ => SolveReport::simple(
                SolveStatus::SearchExhausted,
                SolvePath::GreedyThenBareiss,
                steps,
            ),
        },
        BareissOutcome::Unsupported => SolveReport::simple(
            SolveStatus::UnsupportedAlgebraicShape,
            SolvePath::GreedyThenBareiss,
            steps,
        ),
        BareissOutcome::BudgetExhausted => SolveReport::simple(
            SolveStatus::BudgetExhausted,
            SolvePath::GreedyThenBareiss,
            steps,
        ),
    }
}

// ---------------------------------------------------------------------------
// Fraction-free (Bareiss) elimination
// ---------------------------------------------------------------------------

enum BareissOutcome {
    Solved(Vec<BasePoly>),
    Inconsistent,
    Unsupported,
    BudgetExhausted,
}

/// Fraction-free elimination of the augmented matrix `[columns | target]`.
///
/// Each elimination entry is divided by the previous pivot; the division must
/// be exact.  An inexact division is `Unsupported`, never `Inconsistent`.  After
/// the forward sweep, any row below the rank whose column part is zero but whose
/// target entry is nonzero witnesses inconsistency.  Otherwise the solution is
/// recovered by back-substitution and replayed.
fn solve_bareiss(
    target: &LinearEquation,
    columns: &[LinearEquation],
    budget: &SearchBudget,
) -> (BareissOutcome, usize) {
    if target.is_zero() {
        return (
            BareissOutcome::Solved(vec![BasePoly::zero(); columns.len()]),
            0,
        );
    }
    if budget.max_steps == 0 {
        return (BareissOutcome::BudgetExhausted, 0);
    }

    // Deterministic monomial order: rows are the union of the supports.
    let mut monomials: BTreeSet<Monomial> = BTreeSet::new();
    for column in columns {
        for (monomial, _) in column.terms() {
            monomials.insert(monomial.clone());
        }
    }
    for (monomial, _) in target.terms() {
        monomials.insert(monomial.clone());
    }
    let rows: Vec<Monomial> = monomials.into_iter().collect();

    let row_count = rows.len();
    let column_count = columns.len();
    let mut matrix: Vec<Vec<BasePoly>> = rows
        .iter()
        .map(|monomial| {
            let mut row = Vec::with_capacity(column_count + 1);
            for column in columns {
                row.push(
                    column
                        .coefficient_of(monomial)
                        .cloned()
                        .unwrap_or_else(BasePoly::zero),
                );
            }
            row.push(
                target
                    .coefficient_of(monomial)
                    .cloned()
                    .unwrap_or_else(BasePoly::zero),
            );
            row
        })
        .collect();

    let mut steps = 0usize;
    let mut rank = 0usize;
    let mut previous = BasePoly::constant(1);
    let mut pivots: Vec<(usize, usize)> = Vec::new();
    let mut column = 0usize;
    while column < column_count && rank < row_count {
        let pivot_row = (rank..row_count).find(|&row| !matrix[row][column].is_zero());
        let Some(pivot_row) = pivot_row else {
            column += 1;
            continue;
        };
        if pivot_row != rank {
            matrix.swap(rank, pivot_row);
        }
        let pivot = matrix[rank][column].clone();
        let (head, tail) = matrix.split_at_mut(rank + 1);
        let pivot_row = &head[rank];
        for values in tail.iter_mut() {
            let factor = values[column].clone();
            if factor.is_zero() {
                continue;
            }
            if steps >= budget.max_steps {
                return (BareissOutcome::BudgetExhausted, steps);
            }
            for (entry, value) in values.iter_mut().enumerate().skip(column + 1) {
                let numerator = pivot.mul(value).add(&factor.mul(&pivot_row[entry]).neg());
                let Some(reduced) = numerator.div_exact_poly(&previous) else {
                    return (BareissOutcome::Unsupported, steps);
                };
                *value = reduced;
            }
            values[column] = BasePoly::zero();
            steps += 1;
        }
        pivots.push((rank, column));
        previous = pivot;
        rank += 1;
        column += 1;
    }

    // A row below the rank with a zero column part and a nonzero target entry is
    // an exact inconsistency witness over the fraction field.
    for row in matrix.iter().skip(rank) {
        if row[..column_count].iter().all(BasePoly::is_zero) && !row[column_count].is_zero() {
            return (BareissOutcome::Inconsistent, steps);
        }
    }

    // Back-substitution; free variables are set to zero.
    let mut coefficients = vec![BasePoly::zero(); column_count];
    for &(row, pivot_column) in pivots.iter().rev() {
        let mut accumulated = matrix[row][column_count].clone();
        for variable in pivot_column + 1..column_count {
            if !coefficients[variable].is_zero() {
                accumulated =
                    accumulated.add(&matrix[row][variable].mul(&coefficients[variable]).neg());
            }
        }
        let Some(value) = accumulated.div_exact_poly(&matrix[row][pivot_column]) else {
            return (BareissOutcome::Unsupported, steps);
        };
        coefficients[pivot_column] = value;
    }

    let mut combined = LinearEquation::zero();
    for (column, coefficient) in columns.iter().zip(&coefficients) {
        combined = combined.add(&column.scale(coefficient));
    }
    if combined.same_as(target) {
        (BareissOutcome::Solved(coefficients), steps)
    } else {
        // The elimination was exact but the recovered representative does not
        // replay; this is an admitted-shape limitation, not inconsistency.
        (BareissOutcome::Unsupported, steps)
    }
}

// ---------------------------------------------------------------------------
// The separating functional
// ---------------------------------------------------------------------------

/// Build a separating functional of the form `y = e_m`: a monomial `m` on which
/// every column vanishes but the target does not.
///
/// This is deliberately conservative.  When no such monomial exists the caller
/// falls back to [`SolveStatus::SearchExhausted`]; it never claims inconsistency
/// without a certificate that [`ObstructionCertificate::check`] accepts.
fn separating_functional(
    target: &LinearEquation,
    columns: &[LinearEquation],
) -> Option<ObstructionCertificate> {
    for (monomial, target_coefficient) in target.terms() {
        if target_coefficient.is_zero() {
            continue;
        }
        let absent_from_columns = columns.iter().all(|column| {
            column
                .coefficient_of(monomial)
                .map(BasePoly::is_zero)
                .unwrap_or(true)
        });
        if !absent_from_columns {
            continue;
        }
        let functional = vec![(monomial.clone(), BasePoly::constant(1))];
        let on_columns = columns
            .iter()
            .map(|column| weighted(column, &functional))
            .collect();
        let on_target = weighted(target, &functional);
        let certificate = ObstructionCertificate {
            functional,
            on_columns,
            on_target,
        };
        if certificate.check().is_ok() {
            return Some(certificate);
        }
    }
    None
}

/// Apply a functional to an equation: `Σ_m y_m c[m] · m`.
fn weighted(equation: &LinearEquation, functional: &[(Monomial, BasePoly)]) -> LinearEquation {
    let mut result = LinearEquation::zero();
    for (monomial, weight) in functional {
        if weight.is_zero() {
            continue;
        }
        if let Some(coefficient) = equation.coefficient_of(monomial) {
            let scaled = coefficient.mul(weight);
            if !scaled.is_zero() {
                result.add_monomial(monomial.clone(), scaled);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::arith_derive::Quantity;

    fn q(name: &str) -> Quantity {
        Quantity::value(name)
    }

    fn single(name: &str, coefficient: i64) -> LinearEquation {
        let mut equation = LinearEquation::zero();
        equation.add_term(q(name), BasePoly::constant(coefficient));
        equation
    }

    fn two_term(a: &str, ca: i64, b: &str, cb: i64) -> LinearEquation {
        let mut equation = LinearEquation::zero();
        equation.add_term(q(a), BasePoly::constant(ca));
        equation.add_term(q(b), BasePoly::constant(cb));
        equation
    }

    // The documented counterexample: greedy fails, fraction-free elimination
    // finds the integer solution.
    #[test]
    fn the_complete_solver_recovers_the_integer_counterexample() {
        let columns = vec![two_term("a", 2, "b", 1), single("a", 1)];
        let target = two_term("a", 1, "b", 1);
        let report = solve_complete(&target, &columns, &SearchBudget::unlimited());
        assert_eq!(report.status, SolveStatus::Solved);
        assert_eq!(report.path, SolvePath::GreedyThenBareiss);
        assert_eq!(
            report.coefficients,
            vec![BasePoly::constant(1), BasePoly::constant(-1)]
        );
    }

    // A target monomial absent from every column admits a unit functional.
    #[test]
    fn a_missing_monomial_is_a_certificate() {
        let columns = vec![single("a", 1)];
        let target = single("b", 1);
        let report = solve_complete(&target, &columns, &SearchBudget::unlimited());
        assert_eq!(report.status, SolveStatus::ProvenInconsistent);
        let certificate = report.certificate.expect("a certificate is emitted");
        certificate.check().expect("the certificate checks");
        assert!(!certificate.on_target.is_zero());
    }

    // Inexact division is not inconsistency.
    #[test]
    fn an_inexact_division_is_unsupported_not_inconsistent() {
        let columns = vec![single("a", 2)];
        let target = single("a", 1);
        let report = solve_complete(&target, &columns, &SearchBudget::unlimited());
        assert_eq!(report.status, SolveStatus::UnsupportedAlgebraicShape);
        assert!(report.certificate.is_none());
    }

    #[test]
    fn zero_budget_is_budget_exhausted() {
        let columns = vec![two_term("a", 2, "b", 1), single("a", 1)];
        let target = two_term("a", 1, "b", 1);
        let report = solve_complete(&target, &columns, &SearchBudget::new(0));
        assert_eq!(report.status, SolveStatus::BudgetExhausted);
    }
}

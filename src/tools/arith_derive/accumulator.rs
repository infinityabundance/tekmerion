//! The typed accumulator certificate for the `madd` goal-0 identity (XCII.229).
//!
//! The goal-0 accumulator step used to be a hand-written template: the three
//! named pieces of the conservation (the pre-state invariant, the appended
//! term / product identity, and the carry transition) were combined by a
//! constant `(1, 1, −1)`, the lemma names were literals in `emit.rs`, and the
//! tests only checked that those strings appeared.  This module makes the
//! solver's answer the certificate:
//!
//!  * the three component equations are built from the decoded
//!    [`MaddRelations`] symbols (`A`, `Z_k`, `S_k`/`S_{k+1}`, the decoded
//!    contribution, the carried pair, the post-state accumulator);
//!  * the coefficients are the ones [`solve_complete`] returns for the target
//!    conservation `A' = C_k + Z_k + S_{k+1}` — they are **not** a literal;
//!  * the whole combination is replayed and refused if it does not reproduce
//!    the target exactly.
//!
//! # What the certificate is, and is not
//!
//! The decoded `MaddRelations` are the *coarse* per-pass relations
//! (`A = C_k + z_k + P_k`, `A = z'_k + B*C_{k+1}`, `S_{k+1} = S_k + B^k*P_k`).
//! The certificate is the coarse conservation shape they imply: the solver's
//! `(1, 1, −1)` over `(pre-state, carry, append)` telescopes to the target.
//! The fine step that closes goal 0 in the emitted proof is the *same*
//! `(1, 1, −1)` combination, with the `−B^3*carry` term carried by the fine
//! simulation; this certificate selects that combination's order and signs and
//! supplies the decoded symbols and the solver's coefficients.  It does not by
//! itself synthesise the HOL `REAL_ARITH` skeleton (the reindexing, the
//! register-stability cuts and the `LET_TRANS` bound are still emitted).  See
//! the receipt `research/receipts/xcii229-accumulator-certificate.md` for the
//! honest scope.

use super::defect::linear_form_of_relation;
use super::exact_int::ExactInt;
use super::expr::{Base, BasePoly, LinearEquation, Quantity};
use super::inverse::SearchBudget;
use super::linear_certificate::{
    find_certificate_with_budgets, BudgetExceeded, Budgets, ObstructionRefusal,
};
use super::remainder::MaddRelations;
use super::solve::{
    solve_complete, solve_complete_in_context, SolvePath, SolveReport, SolveStatus,
};
use crate::tools::construction_context::{
    sha256_hex, CacheCapability, ConstructionContext, ContextRefusal,
};

/// One named component equation of the accumulator conservation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccumulatorComponent {
    /// A stable label (`"pre-state"`, `"carry"`, `"append"`).  The label is the
    /// key the emitter uses to look up the HOL lemma names, so the mapping
    /// lives in one typed place rather than at the call site.
    pub label: String,
    /// The exact component equation (`lhs - rhs = 0`).
    pub equation: LinearEquation,
}

/// A typed certificate for the goal-0 accumulator identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccumulatorCertificate {
    /// The three named component equations, in the solver's component order.
    pub components: Vec<AccumulatorComponent>,
    /// The solver's coefficients, one per component, in the same order.
    pub coefficients: Vec<BasePoly>,
    /// The conservation the coefficients reproduce exactly:
    /// `A' - C_k - Z_k - S_{k+1} = 0`.
    pub target: LinearEquation,
    /// The complete solve report (status, path, steps) for the record.
    pub report: SolveReport,
}

/// Why the certificate could not be produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccumulatorRefusal {
    /// A decoded symbol the construction needs is absent from the relations.
    MissingComponent(String),
    /// The solver did not return `Solved`, or its answer did not replay.
    NotSolvable(String),
}

/// A typed refusal from the context-aware accumulator production path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccumulatorContextRefusal {
    /// The mathematical construction or solver refused.
    Accumulator(AccumulatorRefusal),
    /// The shared construction context refused (capability, conflict or state).
    Context(ContextRefusal),
}

impl From<AccumulatorRefusal> for AccumulatorContextRefusal {
    fn from(value: AccumulatorRefusal) -> Self {
        AccumulatorContextRefusal::Accumulator(value)
    }
}

impl From<ContextRefusal> for AccumulatorContextRefusal {
    fn from(value: ContextRefusal) -> Self {
        AccumulatorContextRefusal::Context(value)
    }
}

impl AccumulatorContextRefusal {
    /// Stable refusal code used in traces and tests.
    pub fn code(&self) -> &'static str {
        match self {
            AccumulatorContextRefusal::Accumulator(AccumulatorRefusal::MissingComponent(_)) => {
                "accumulator-missing-component"
            }
            AccumulatorContextRefusal::Accumulator(AccumulatorRefusal::NotSolvable(_)) => {
                "accumulator-not-solvable"
            }
            AccumulatorContextRefusal::Context(refusal) => refusal.code(),
        }
    }
}

impl std::fmt::Display for AccumulatorContextRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AccumulatorContextRefusal::Accumulator(refusal) => write!(f, "{refusal:?}"),
            AccumulatorContextRefusal::Context(refusal) => write!(f, "{refusal}"),
        }
    }
}

impl std::error::Error for AccumulatorContextRefusal {}

/// Why the exact rational linear-certificate finder could not supply the
/// accumulator coefficients and the [`solve_complete`] fallback must run.
///
/// Every variant is a typed fallback reason, not an error in the certificate:
/// the accumulator construction still succeeds through `solve_complete`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinearCertificateRefusal {
    /// A component or the target lies outside the rational linear fragment
    /// (a degree >= 2 monomial, a `Z[B]` coefficient, or an atom-name clash).
    OutsideLinearFragment { detail: String },
    /// The finder stopped on an explicit budget before certifying the system.
    BudgetExceeded(BudgetExceeded),
    /// The target is not in the rational span of the component equations.
    OutOfSpan {
        rank_facts: usize,
        rank_with_target: usize,
    },
    /// A rational solution exists but its common denominator is not 1, so the
    /// certificate is scaled rather than an integral `lambda`.
    NonUnitDenominator { denominator: String },
    /// The finder returned in span without a materialised integer certificate.
    Uncertified {
        rank_facts: usize,
        rank_with_target: usize,
    },
    /// The finder's lambda vector does not have one coefficient per component.
    ShapeMismatch { expected: usize, found: usize },
}

/// The coefficient vector produced by the exact linear-certificate finder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinearCertificateSolution {
    /// The integral `lambda` coefficients, one per component in component order.
    pub coefficients: Vec<BasePoly>,
    /// Elimination update steps the finder processed.
    pub eliminations: u64,
    /// Sparse fill-in entries the finder created.
    pub fill_in: u64,
}

impl AccumulatorCertificate {
    /// Replay `Σ coefficients · components` and require it to equal `target`.
    ///
    /// This is the same check [`accumulator_certificate`] performs before it
    /// returns; it is public so a caller (or a test) can re-derive the identity
    /// from the certificate alone, not from the emitted text.
    pub fn check(&self) -> Result<(), String> {
        replay_accumulator_combination(&self.components, &self.coefficients, &self.target)
    }

    /// Whether the coefficients came from the exact linear-certificate finder
    /// (`find_certificate_with_budgets`) rather than the `solve_complete`
    /// fallback.
    pub fn certificate_finder_used(&self) -> bool {
        self.report.path == SolvePath::LinearCertificate
    }

    /// The typed path that produced the coefficients.
    pub fn provenance(&self) -> SolvePath {
        self.report.path
    }
}

/// Replay `Σ coefficients · components` against `target`.
fn replay_accumulator_combination(
    components: &[AccumulatorComponent],
    coefficients: &[BasePoly],
    target: &LinearEquation,
) -> Result<(), String> {
    if components.len() != coefficients.len() {
        return Err(format!(
            "the certificate has {} components but {} coefficients",
            components.len(),
            coefficients.len()
        ));
    }
    let mut combined = LinearEquation::zero();
    for (component, coefficient) in components.iter().zip(coefficients) {
        combined = combined.add(&component.equation.scale(coefficient));
    }
    if combined.same_as(target) {
        Ok(())
    } else {
        Err(format!(
            "the certificate does not replay: the combination is `{}` but the target is `{}`",
            render(&combined),
            render(target)
        ))
    }
}

/// Convert an [`ExactInt`] constant to a [`BasePoly`] constant.
fn base_poly_constant(value: &ExactInt) -> BasePoly {
    if value.is_zero() {
        BasePoly::zero()
    } else {
        BasePoly::from_exact_coeffs(vec![value.clone()])
    }
}

/// Convert a linear-fragment refusal from [`linear_form_of_relation`].
fn linear_refusal(refusal: ObstructionRefusal) -> LinearCertificateRefusal {
    match refusal {
        ObstructionRefusal::Budget(err) => LinearCertificateRefusal::BudgetExceeded(err),
        ObstructionRefusal::OutsideLinearFragment { detail } => {
            LinearCertificateRefusal::OutsideLinearFragment { detail }
        }
    }
}

/// Run the exact rational linear-certificate finder on the accumulator
/// component equations and the target.
///
/// The component equations and the target are converted with
/// [`linear_form_of_relation`], so a `Z[B]` coefficient or degree >= 2 monomial
/// is a typed [`LinearCertificateRefusal::OutsideLinearFragment`] rather than a
/// silent drop.  When the finder certifies the target with a denominator of 1
/// (an integral `lambda`), its exact coefficients are returned in component
/// order.  Any other outcome is a typed refusal and leaves the caller to fall
/// back to [`solve_complete`].
pub fn linear_certificate_coefficients(
    components: &[AccumulatorComponent],
    target: &LinearEquation,
    budgets: &Budgets,
) -> Result<LinearCertificateSolution, LinearCertificateRefusal> {
    let forms: Vec<super::linear_certificate::LinearForm> = components
        .iter()
        .map(|component| linear_form_of_relation(&component.equation).map_err(linear_refusal))
        .collect::<Result<_, _>>()?;
    let target_form = linear_form_of_relation(target).map_err(linear_refusal)?;
    let certificate = find_certificate_with_budgets(&forms, &target_form, budgets)
        .map_err(LinearCertificateRefusal::BudgetExceeded)?;
    if let Some(exceeded) = certificate.budget_exceeded {
        return Err(LinearCertificateRefusal::BudgetExceeded(exceeded));
    }
    if !certificate.in_span() {
        return Err(LinearCertificateRefusal::OutOfSpan {
            rank_facts: certificate.rank_facts,
            rank_with_target: certificate.rank_with_target,
        });
    }
    if !certificate.is_certified() {
        return Err(LinearCertificateRefusal::Uncertified {
            rank_facts: certificate.rank_facts,
            rank_with_target: certificate.rank_with_target,
        });
    }
    if !certificate.is_unscaled() {
        return Err(LinearCertificateRefusal::NonUnitDenominator {
            denominator: certificate.denominator.to_string(),
        });
    }
    if let Some(rational) = &certificate.rational_lambda {
        if let Some(non_integral) = rational.iter().find(|fraction| !fraction.is_integer()) {
            return Err(LinearCertificateRefusal::NonUnitDenominator {
                denominator: format!(
                    "{}/{}",
                    non_integral.numerator(),
                    non_integral.denominator()
                ),
            });
        }
    }
    let Some(lambda) = certificate.lambda else {
        return Err(LinearCertificateRefusal::Uncertified {
            rank_facts: certificate.rank_facts,
            rank_with_target: certificate.rank_with_target,
        });
    };
    if lambda.len() != components.len() {
        return Err(LinearCertificateRefusal::ShapeMismatch {
            expected: components.len(),
            found: lambda.len(),
        });
    }
    Ok(LinearCertificateSolution {
        coefficients: lambda.iter().map(base_poly_constant).collect(),
        eliminations: certificate.eliminations,
        fill_in: certificate.fill_in,
    })
}

/// Canonical text rendering of an equation, independent of insertion order.
fn equation_canonical_text(equation: &LinearEquation) -> String {
    let order: Vec<super::expr::Monomial> =
        equation.canonical_monomials().keys().cloned().collect();
    equation.render_monomials_with(Base::Symbol, &order)
}

/// Build the three accumulator components and conservation target from the
/// decoded `madd` relations.
fn build_accumulator_system(
    relations: &MaddRelations,
) -> Result<(Vec<AccumulatorComponent>, LinearEquation), AccumulatorRefusal> {
    // The symbols the construction reads.  `A`, `Z_k` and the two `S` atoms are
    // decoded quantities that must be present in their relations; `P` is the
    // decoded inner contribution; `C_k` is the coarse carrier symbol and `A'`
    // the post-state accumulator.
    let a = Quantity::value("A");
    let z = Quantity::value("Z_k");
    let s_pre = Quantity::value("S_k");
    let s_post = Quantity::value("S_{k+1}");
    let c = Quantity::value("C_k");
    let p = relations.contribution.clone();
    let a_post = Quantity::value("A'");

    if relations.carrier_in.coefficient(&a).is_none()
        || relations.carrier_out.coefficient(&a).is_none()
    {
        return Err(AccumulatorRefusal::MissingComponent(
            "A (the per-pass accumulator) is absent from the carrier relations".to_string(),
        ));
    }
    if relations.remainder_in.coefficient(&z).is_none() {
        return Err(AccumulatorRefusal::MissingComponent(
            "Z_k (the destination remainder) is absent from the pre-store split".to_string(),
        ));
    }
    if !relations.weighted.mentions(&s_pre) || !relations.weighted.mentions(&s_post) {
        return Err(AccumulatorRefusal::MissingComponent(
            "S_k / S_{k+1} (the weighted partial sum) are absent from relation (5)".to_string(),
        ));
    }
    if !relations.weighted.mentions(&p) && !relations.carrier_in.mentions(&p) {
        return Err(AccumulatorRefusal::MissingComponent(
            "P (the decoded inner contribution) is absent".to_string(),
        ));
    }

    let one = BasePoly::constant(1);
    let neg_one = BasePoly::constant(-1);

    // pre-state: A - C_k - Z_k - S_k = 0.
    let mut pre_state = LinearEquation::zero();
    pre_state.add_term(a.clone(), one.clone());
    pre_state.add_term(c.clone(), neg_one.clone());
    pre_state.add_term(z.clone(), neg_one.clone());
    pre_state.add_term(s_pre.clone(), neg_one.clone());

    // carry: A' - A - P = 0.
    let mut carry = LinearEquation::zero();
    carry.add_term(a_post.clone(), one.clone());
    carry.add_term(a.clone(), neg_one.clone());
    carry.add_term(p.clone(), neg_one.clone());

    // append: S_{k+1} - S_k - P = 0.
    let mut append = LinearEquation::zero();
    append.add_term(s_post.clone(), one.clone());
    append.add_term(s_pre.clone(), neg_one.clone());
    append.add_term(p, neg_one.clone());

    // target: A' - C_k - Z_k - S_{k+1} = 0.
    let mut target = LinearEquation::zero();
    target.add_term(a_post, one);
    target.add_term(c, neg_one.clone());
    target.add_term(z, neg_one.clone());
    target.add_term(s_post, neg_one);

    Ok((
        vec![
            AccumulatorComponent {
                label: "pre-state".to_string(),
                equation: pre_state,
            },
            AccumulatorComponent {
                label: "carry".to_string(),
                equation: carry,
            },
            AccumulatorComponent {
                label: "append".to_string(),
                equation: append,
            },
        ],
        target,
    ))
}

/// Build the accumulator certificate from the decoded `madd` relations.
///
/// The three components are
///
/// ```text
/// pre-state  A - C_k - Z_k - S_k       = 0   the per-pass invariant before the append
/// carry      A' - A - P                = 0   the accumulator / carry transition
/// append     S_{k+1} - S_k - P         = 0   the appended term (the product identity)
/// ```
///
/// and the target is `A' - C_k - Z_k - S_{k+1} = 0`.  The solver is asked to
/// express the target as a combination of the components; the returned
/// coefficients are stored, and the combination is replayed before the
/// certificate is returned.  If a decoded symbol the construction needs is
/// absent, the result is [`AccumulatorRefusal::MissingComponent`]; if the
/// solver does not return `Solved` (or its answer does not replay), the result
/// is [`AccumulatorRefusal::NotSolvable`].
pub fn accumulator_certificate(
    relations: &MaddRelations,
) -> Result<AccumulatorCertificate, AccumulatorRefusal> {
    let mut context = ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve]);
    match accumulator_certificate_in_context(&mut context, relations) {
        Ok(certificate) => Ok(certificate),
        Err(AccumulatorContextRefusal::Accumulator(refusal)) => Err(refusal),
        Err(AccumulatorContextRefusal::Context(refusal)) => Err(AccumulatorRefusal::NotSolvable(
            format!("construction context refused: {refusal}"),
        )),
    }
}

/// Build the accumulator certificate through a caller-owned shared
/// [`ConstructionContext`] (T11.118.19).
///
/// This is the production arithmetic-generation consumer of the adaptive exact
/// solver: the context must permit [`CacheCapability::AdaptiveExactSolve`], the
/// decoded relations, components and target are recorded as content-addressed
/// semantics/workspace entries with a dependency chain, and the run's residual
/// obligation is discharged only after the combination replays exactly.  The
/// solver fallback in [`accumulator_solve_report_in_context`] runs
/// [`solve_complete_in_context`], so a real arithmetic-generation call carries
/// the exact workspace and dependency graph instead of a throwaway context.
pub fn accumulator_certificate_in_context(
    context: &mut ConstructionContext,
    relations: &MaddRelations,
) -> Result<AccumulatorCertificate, AccumulatorContextRefusal> {
    context.require_capability(
        CacheCapability::AdaptiveExactSolve,
        "accumulator-certificate",
    )?;
    let (components, target) = build_accumulator_system(relations)?;
    let relation_text = format!(
        "carrier_in={}\ncarrier_out={}\nremainder_in={}\nweighted={}",
        equation_canonical_text(&relations.carrier_in),
        equation_canonical_text(&relations.carrier_out),
        equation_canonical_text(&relations.remainder_in),
        equation_canonical_text(&relations.weighted),
    );
    let relation_digest = sha256_hex(relation_text.as_bytes());
    context.record_semantics(
        &format!("accumulator.relations:{relation_digest}"),
        &relation_text,
    )?;
    let relation_node = format!("accumulator:relations:{relation_digest}");
    context.record_dependency(&relation_node, "madd-relations", &relation_digest, &[])?;
    let run_index = context.residual_state().entries().len();
    let residual_key = format!("accumulator.certificate:{relation_digest}:{run_index}");
    context.open_residual(
        &residual_key,
        "accumulator-conservation-replay",
        &format!("components={}", components.len()),
    )?;
    let outcome = (|| -> Result<AccumulatorCertificate, AccumulatorContextRefusal> {
        let report = accumulator_solve_report_in_context(context, &components, &target)?;
        let certificate = AccumulatorCertificate {
            components,
            coefficients: report.coefficients.clone(),
            target,
            report,
        };
        certificate
            .check()
            .map_err(|detail| AccumulatorRefusal::NotSolvable(detail))?;
        let mut result_text = format!(
            "status={:?};path={:?};steps={};coefficients={}",
            certificate.report.status,
            certificate.report.path,
            certificate.report.steps,
            certificate.coefficients.len()
        );
        for (index, coefficient) in certificate.coefficients.iter().enumerate() {
            result_text.push_str(&format!(
                ";coefficient[{index}]={}",
                coefficient.render(Base::Symbol)
            ));
        }
        let result_digest = sha256_hex(result_text.as_bytes());
        context.record_semantics(&format!("accumulator.result:{result_digest}"), &result_text)?;
        context.record_exact_int(
            &format!("accumulator.coefficients:{result_digest}"),
            certificate.coefficients.len() as i128,
        )?;
        let result_node = format!("accumulator:result:{result_digest}");
        context.record_dependency(
            &result_node,
            "accumulator-certificate",
            &result_digest,
            &[&relation_node],
        )?;
        Ok(certificate)
    })();
    match outcome {
        Ok(certificate) => {
            context.discharge_residual(&residual_key, "combination replayed exactly")?;
            Ok(certificate)
        }
        Err(error) => {
            let _ = context.mark_residual(&residual_key, &error.code());
            Err(error)
        }
    }
}

/// Produce the accumulator solve report from the components and target.
///
/// This is the single production decision between the exact rational
/// linear-certificate finder and the `solve_complete` fallback.  If the finder
/// certifies the system in the rational linear fragment with denominator 1 and
/// the combination replays, the report records
/// [`SolvePath::LinearCertificate`] and its coefficients are the finder's exact
/// `lambda` in component order.  Otherwise the existing [`solve_complete`] path
/// runs and its report/coefficients are preserved unchanged.
pub fn accumulator_solve_report(
    components: &[AccumulatorComponent],
    target: &LinearEquation,
) -> Result<SolveReport, AccumulatorRefusal> {
    let mut context = ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve]);
    match accumulator_solve_report_in_context(&mut context, components, target) {
        Ok(report) => Ok(report),
        Err(AccumulatorContextRefusal::Accumulator(refusal)) => Err(refusal),
        Err(AccumulatorContextRefusal::Context(refusal)) => Err(AccumulatorRefusal::NotSolvable(
            format!("construction context refused: {refusal}"),
        )),
    }
}

/// Produce the accumulator solve report through a caller-owned shared
/// [`ConstructionContext`] (T11.118.19).
///
/// The linear-certificate finder path records its exact elimination/fill-in
/// counts and result semantics in the context.  The `solve_complete` fallback
/// is [`solve_complete_in_context`], so the adaptive exact solver records its
/// target/columns/result dependency chain and residual obligation in the same
/// context instead of a throwaway one.
pub fn accumulator_solve_report_in_context(
    context: &mut ConstructionContext,
    components: &[AccumulatorComponent],
    target: &LinearEquation,
) -> Result<SolveReport, AccumulatorContextRefusal> {
    context.require_capability(CacheCapability::AdaptiveExactSolve, "accumulator-solve")?;
    let target_text = equation_canonical_text(target);
    let target_digest = sha256_hex(target_text.as_bytes());
    context.record_semantics(&format!("accumulator.target:{target_digest}"), &target_text)?;
    let mut components_text = String::new();
    for (index, component) in components.iter().enumerate() {
        components_text.push_str(&format!(
            "component[{index}]:{}={}\n",
            component.label,
            equation_canonical_text(&component.equation)
        ));
    }
    let components_digest = sha256_hex(components_text.as_bytes());
    context.record_semantics(
        &format!("accumulator.components:{components_digest}"),
        &components_text,
    )?;
    let target_node = format!("accumulator:target:{target_digest}");
    let components_node = format!("accumulator:components:{components_digest}");
    context.record_dependency(&target_node, "accumulator-target", &target_digest, &[])?;
    context.record_dependency(
        &components_node,
        "accumulator-components",
        &components_digest,
        &[],
    )?;
    let run_index = context.residual_state().entries().len();
    let residual_key = format!("accumulator.solve:{components_digest}:{run_index}");
    context.open_residual(
        &residual_key,
        "accumulator-solve-report",
        &format!("components={}", components.len()),
    )?;
    let outcome = (|| -> Result<SolveReport, AccumulatorContextRefusal> {
        if let Ok(solution) =
            linear_certificate_coefficients(components, target, &Budgets::default())
        {
            if replay_accumulator_combination(components, &solution.coefficients, target).is_ok() {
                context.record_semantics("accumulator.solve.path", "linear-certificate")?;
                context.record_exact_int(
                    &format!("accumulator.eliminations:{components_digest}"),
                    solution.eliminations as i128,
                )?;
                context.record_exact_int(
                    &format!("accumulator.fill_in:{components_digest}"),
                    solution.fill_in as i128,
                )?;
                return Ok(SolveReport {
                    status: SolveStatus::Solved,
                    path: SolvePath::LinearCertificate,
                    coefficients: solution.coefficients,
                    certificate: None,
                    steps: solution.eliminations.min(usize::MAX as u64) as usize,
                });
            }
        }
        context.record_semantics("accumulator.solve.path", "solve-complete-fallback")?;
        let columns: Vec<LinearEquation> = components
            .iter()
            .map(|component| component.equation.clone())
            .collect();
        let report =
            solve_complete_in_context(context, target, &columns, &SearchBudget::unlimited())?;
        if report.status != SolveStatus::Solved {
            return Err(AccumulatorContextRefusal::Accumulator(
                AccumulatorRefusal::NotSolvable(format!(
                    "the solver did not solve the target conservation: {:?}",
                    report
                )),
            ));
        }
        Ok(report)
    })();
    match outcome {
        Ok(report) => {
            context.discharge_residual(&residual_key, "accumulator solve report produced")?;
            Ok(report)
        }
        Err(error) => {
            let _ = context.mark_residual(&residual_key, &error.code());
            Err(error)
        }
    }
}

/// Render a relation over its own support, for diagnostics.
fn render(relation: &LinearEquation) -> String {
    super::remainder::render_relation(relation, &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The synthetic conservation the decoded relations instantiate: the
    /// solver must recover `(1, 1, −1)` and the combination must replay.
    #[test]
    fn the_identity_has_the_constant_solver_coefficients() {
        let mut pre = LinearEquation::zero();
        pre.add_term(Quantity::value("A"), BasePoly::constant(1));
        pre.add_term(Quantity::value("C"), BasePoly::constant(-1));
        pre.add_term(Quantity::value("Z"), BasePoly::constant(-1));
        pre.add_term(Quantity::value("S_pre"), BasePoly::constant(-1));
        let mut carry = LinearEquation::zero();
        carry.add_term(Quantity::value("A_post"), BasePoly::constant(1));
        carry.add_term(Quantity::value("A"), BasePoly::constant(-1));
        carry.add_term(Quantity::value("P"), BasePoly::constant(-1));
        let mut append = LinearEquation::zero();
        append.add_term(Quantity::value("S_post"), BasePoly::constant(1));
        append.add_term(Quantity::value("S_pre"), BasePoly::constant(-1));
        append.add_term(Quantity::value("P"), BasePoly::constant(-1));
        let mut target = LinearEquation::zero();
        target.add_term(Quantity::value("A_post"), BasePoly::constant(1));
        target.add_term(Quantity::value("C"), BasePoly::constant(-1));
        target.add_term(Quantity::value("Z"), BasePoly::constant(-1));
        target.add_term(Quantity::value("S_post"), BasePoly::constant(-1));

        let report = solve_complete(
            &target,
            &[pre.clone(), carry.clone(), append.clone()],
            &SearchBudget::unlimited(),
        );
        assert_eq!(report.status, SolveStatus::Solved, "{report:?}");
        assert_eq!(
            report.coefficients,
            vec![
                BasePoly::constant(1),
                BasePoly::constant(1),
                BasePoly::constant(-1)
            ],
            "{report:?}"
        );
        let certificate = AccumulatorCertificate {
            components: vec![
                AccumulatorComponent {
                    label: "pre-state".to_string(),
                    equation: pre,
                },
                AccumulatorComponent {
                    label: "carry".to_string(),
                    equation: carry,
                },
                AccumulatorComponent {
                    label: "append".to_string(),
                    equation: append,
                },
            ],
            coefficients: report.coefficients.clone(),
            target,
            report,
        };
        certificate.check().expect("the combination replays");
    }

    /// The production accumulator system (the decoded relations' three
    /// components and target) is solved by the exact linear certificate finder
    /// in the rational linear fragment and its integral lambda is (1, 1, -1).
    #[test]
    fn the_linear_certificate_finder_solves_the_production_system() {
        let (a, z, s_pre, s_post, c, p, a_post) = production_symbols();
        let (components, target) = production_components(&a, &z, &s_pre, &s_post, &c, &p, &a_post);
        let solution = linear_certificate_coefficients(&components, &target, &Budgets::default())
            .expect("the production accumulator system is in the rational linear fragment");
        assert_eq!(
            solution.coefficients,
            vec![
                BasePoly::constant(1),
                BasePoly::constant(1),
                BasePoly::constant(-1),
            ]
        );
        replay_accumulator_combination(&components, &solution.coefficients, &target)
            .expect("the finder's combination replays");
    }

    /// A non-unit rational system (here `2*x = 1`, whose integral certificate
    /// has denominator 2) is refused with a typed non-unit denominator so the
    /// caller can fall back to solve_complete.
    #[test]
    fn a_non_unit_denominator_is_refused_for_fallback() {
        let mut component = LinearEquation::zero();
        component.add_term(Quantity::value("x"), BasePoly::constant(2));
        let mut target = LinearEquation::zero();
        target.add_term(Quantity::value("x"), BasePoly::constant(1));
        let components = vec![AccumulatorComponent {
            label: "single".to_string(),
            equation: component,
        }];
        match linear_certificate_coefficients(&components, &target, &Budgets::default()) {
            Err(LinearCertificateRefusal::NonUnitDenominator { denominator }) => {
                assert_eq!(denominator, "2");
            }
            other => panic!("a non-unit rational must be refused: {other:?}"),
        }
    }

    /// A component with a `Z[B]` coefficient is outside the rational linear
    /// fragment; the finder refuses it formally so the fallback path runs.
    #[test]
    fn an_outside_fragment_component_is_refused_for_fallback() {
        let mut component = LinearEquation::zero();
        component.add_term(Quantity::value("x"), BasePoly::base_pow(1));
        let mut target = LinearEquation::zero();
        target.add_term(Quantity::value("x"), BasePoly::base_pow(1));
        let components = vec![AccumulatorComponent {
            label: "weighted".to_string(),
            equation: component,
        }];
        match linear_certificate_coefficients(&components, &target, &Budgets::default()) {
            Err(LinearCertificateRefusal::OutsideLinearFragment { .. }) => {}
            other => panic!("a B-weighted coefficient must be outside the fragment: {other:?}"),
        }
    }

    fn production_symbols() -> (
        Quantity,
        Quantity,
        Quantity,
        Quantity,
        Quantity,
        Quantity,
        Quantity,
    ) {
        (
            Quantity::value("A"),
            Quantity::value("Z_k"),
            Quantity::value("S_k"),
            Quantity::value("S_{k+1}"),
            Quantity::value("C_k"),
            Quantity::value("P"),
            Quantity::value("A'"),
        )
    }

    fn production_components(
        a: &Quantity,
        z: &Quantity,
        s_pre: &Quantity,
        s_post: &Quantity,
        c: &Quantity,
        p: &Quantity,
        a_post: &Quantity,
    ) -> (Vec<AccumulatorComponent>, LinearEquation) {
        let one = BasePoly::constant(1);
        let neg_one = BasePoly::constant(-1);
        let mut pre_state = LinearEquation::zero();
        pre_state.add_term(a.clone(), one.clone());
        pre_state.add_term(c.clone(), neg_one.clone());
        pre_state.add_term(z.clone(), neg_one.clone());
        pre_state.add_term(s_pre.clone(), neg_one.clone());
        let mut carry = LinearEquation::zero();
        carry.add_term(a_post.clone(), one.clone());
        carry.add_term(a.clone(), neg_one.clone());
        carry.add_term(p.clone(), neg_one.clone());
        let mut append = LinearEquation::zero();
        append.add_term(s_post.clone(), one.clone());
        append.add_term(s_pre.clone(), neg_one.clone());
        append.add_term(p.clone(), neg_one.clone());
        let mut target = LinearEquation::zero();
        target.add_term(a_post.clone(), one);
        target.add_term(c.clone(), neg_one.clone());
        target.add_term(z.clone(), neg_one.clone());
        target.add_term(s_post.clone(), neg_one);
        (
            vec![
                AccumulatorComponent {
                    label: "pre-state".to_string(),
                    equation: pre_state,
                },
                AccumulatorComponent {
                    label: "carry".to_string(),
                    equation: carry,
                },
                AccumulatorComponent {
                    label: "append".to_string(),
                    equation: append,
                },
            ],
            target,
        )
    }
}

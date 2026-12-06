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

use super::expr::{BasePoly, LinearEquation, Quantity};
use super::inverse::SearchBudget;
use super::remainder::MaddRelations;
use super::solve::{solve_complete, SolveReport, SolveStatus};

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

impl AccumulatorCertificate {
    /// Replay `Σ coefficients · components` and require it to equal `target`.
    ///
    /// This is the same check [`accumulator_certificate`] performs before it
    /// returns; it is public so a caller (or a test) can re-derive the identity
    /// from the certificate alone, not from the emitted text.
    pub fn check(&self) -> Result<(), String> {
        if self.components.len() != self.coefficients.len() {
            return Err(format!(
                "the certificate has {} components but {} coefficients",
                self.components.len(),
                self.coefficients.len()
            ));
        }
        let mut combined = LinearEquation::zero();
        for (component, coefficient) in self.components.iter().zip(&self.coefficients) {
            combined = combined.add(&component.equation.scale(coefficient));
        }
        if combined.same_as(&self.target) {
            Ok(())
        } else {
            Err(format!(
                "the certificate does not replay: the combination is `{}` but the target is `{}`",
                render(&combined),
                render(&self.target)
            ))
        }
    }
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

    let components = vec![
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
    ];
    let columns: Vec<LinearEquation> = components
        .iter()
        .map(|component| component.equation.clone())
        .collect();
    let report = solve_complete(&target, &columns, &SearchBudget::unlimited());
    if report.status != SolveStatus::Solved {
        return Err(AccumulatorRefusal::NotSolvable(format!(
            "the solver did not solve the target conservation: {:?}",
            report
        )));
    }

    let certificate = AccumulatorCertificate {
        components,
        coefficients: report.coefficients.clone(),
        target,
        report,
    };
    certificate
        .check()
        .map_err(AccumulatorRefusal::NotSolvable)?;
    Ok(certificate)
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
}

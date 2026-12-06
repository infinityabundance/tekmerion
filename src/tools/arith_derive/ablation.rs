//! The equal-budget 2×2 ablation for the residual-directed `madd` discovery
//! (T11.40.9.3).
//!
//! The pre-registered experiment flips two representation levers independently
//! and records the outcome, the solver status/path, the residual directions and
//! the generators for each arm:
//!
//! | arm | exponential ghost `W` | monomial keys (`max_degree`) | probe |
//! |---|---|---|---|
//! | `A0NoGhostNoMonomials` | off | off (1) | pre-store remainder probe |
//! | `A1GhostNoMonomials`   | on  | off (1) | frame system (`discover_with`) |
//! | `A2NoGhostMonomials`   | off | on  (2) | pre-store remainder probe |
//! | `A3GhostAndMonomials`  | on  | on  (2) | frame system (`discover_with`) |
//!
//! All four arms use the **same** [`SearchBudget`] and the same `outer`/`inner`
//! inputs.  Every arm records the budget it ran with.
//!
//! # The no-ghost arms are the XCII.175 pre-store probe
//!
//! A [`super::FrameSystem`] is *defined* from the exponential ghost, so the two
//! no-ghost arms are not frame runs: per the brief they use the pre-store
//! remainder probe (`Z_k = B^k*z_k + R`), the probe XCII.175 ran.  That probe
//! admits only the decoded per-pass step and the decoded inner summary as local
//! facts and deliberately **omits** `R` and the positional weight from its basis;
//! it obstructs with the missing directions `{Z_k, B^k*z_k, R}`.
//!
//! The modern [`super::discover_madd_remainder`] (XCII.176/177) *derives* the
//! remainder because it additionally admits the memory partition and the decode
//! as justified local facts.  Using it here would report `Candidate` for the
//! no-ghost arms and would silently change the pre-registered baseline.  The
//! harness therefore reconstructs the XCII.175 probe from
//! [`super::decoded_madd_relations`] — the ghost-free decoding half of
//! `discover_madd_remainder` — so the no-ghost arms genuinely carry no `W`.  The
//! difference between the historical probe and the modern function is recorded
//! in `research/receipts/xcii187-ablation.md`, not hidden.
//!
//! The monomial lever (`A0` vs `A2`) does not affect the pre-store probe: the
//! probe is a decomposition over singleton local equations, so `A0` and `A2`
//! are structurally identical.  That is itself the result — monomial keys alone,
//! without the ghost, do not name the `madd` correction.
//!
//! Nothing here runs the kernel; an outcome is a proposal or an obstruction over
//! the supplied basis, never an impossibility proof.

use super::{
    decoded_madd_relations, madd_frame, solve_complete, AdmissibleBasis, ArithmeticRelation,
    BasePoly, BasisElement, DiscoveryConfig, DiscoveryOutcome, ExactInverseTelescoper, FrameSystem,
    LinearEquation, LocalEquation, MaddRelations, Monomial, OuterComposition, Quantity,
    SearchBudget, SemanticTransition, SolvePath, SolveReport, SolveStatus, Summation,
};

/// The four pre-registered arms of the 2×2 ablation (T11.40.9.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmId {
    /// No ghost, no monomial keys: the XCII.175 pre-store remainder probe.
    A0NoGhostNoMonomials,
    /// The ghost without monomial keys.
    A1GhostNoMonomials,
    /// Monomial keys without the ghost: again the pre-store remainder probe.
    A2NoGhostMonomials,
    /// The ghost and monomial keys: the frame difference.
    A3GhostAndMonomials,
}

/// One arm's measured result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AblationArm {
    /// Which arm this is.
    pub id: ArmId,
    /// The discovery outcome.  `Candidate` carries its [`super::DiscoveryBranch`];
    /// `Obstruction` carries the residual and the missing directions.
    pub outcome: DiscoveryOutcome,
    /// The exact solver's status when a solve ran; `None` when the arm was
    /// refused before any solve (an `Unsupported` construction).
    pub status: Option<SolveStatus>,
    /// The path the solver took; `None` alongside `status`.
    pub path: Option<SolvePath>,
    /// The residual's monomials, rendered.  For an obstruction these are the
    /// directions the supplied basis did not cover.
    pub residual_directions: Vec<String>,
    /// The generator monomials the residual proposed, rendered (frame arms only).
    pub generators: Vec<String>,
    /// The `max_steps` budget, recorded on every arm.
    pub budget: usize,
    /// Why an arm could not be constructed or a frame run was `Unsupported`.
    pub reason: Option<String>,
}

impl AblationArm {
    fn unsupported(id: ArmId, budget: &SearchBudget, reason: impl Into<String>) -> AblationArm {
        AblationArm {
            id,
            outcome: DiscoveryOutcome::Unsupported,
            status: None,
            path: None,
            residual_directions: Vec::new(),
            generators: Vec::new(),
            budget: budget.max_steps,
            reason: Some(reason.into()),
        }
    }
}

/// Run all four arms at equal budget on the same decoded `outer`/`inner` inputs.
///
/// The arms are returned in pre-registered order `A0, A1, A2, A3`.
pub fn run_madd_ablation(
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
) -> Vec<AblationArm> {
    let relations = decoded_madd_relations(outer, inner);
    vec![
        no_ghost_arm(ArmId::A0NoGhostNoMonomials, relations.as_ref(), budget),
        frame_arm(
            ArmId::A1GhostNoMonomials,
            outer,
            inner,
            budget,
            DiscoveryConfig::ablated(true, false),
        ),
        no_ghost_arm(ArmId::A2NoGhostMonomials, relations.as_ref(), budget),
        frame_arm(
            ArmId::A3GhostAndMonomials,
            outer,
            inner,
            budget,
            DiscoveryConfig::ablated(true, true),
        ),
    ]
}

// ---------------------------------------------------------------------------
// The no-ghost arms: the pre-store remainder probe
// ---------------------------------------------------------------------------

fn no_ghost_arm(
    id: ArmId,
    relations: Option<&MaddRelations>,
    budget: &SearchBudget,
) -> AblationArm {
    let Some(relations) = relations else {
        return AblationArm::unsupported(
            id,
            budget,
            "the decoded chain does not determine the madd relations (decoded_madd_relations returned None)",
        );
    };
    match prestore_probe(relations, budget) {
        Ok((outcome, report)) => {
            let residual = match &outcome {
                DiscoveryOutcome::Obstruction { residual, .. } => residual.relation().clone(),
                _ => relations.remainder_in.clone(),
            };
            AblationArm {
                id,
                outcome,
                status: Some(report.status),
                path: Some(report.path),
                residual_directions: directions(&residual),
                generators: Vec::new(),
                budget: budget.max_steps,
                reason: None,
            }
        }
        Err(reason) => AblationArm::unsupported(id, budget, reason),
    }
}

/// The XCII.175 pre-store probe: `Z_k = B^k*z_k + R` over the decoded per-pass
/// step and the decoded inner summary, with a basis that omits `R` and the
/// positional weight.
fn prestore_probe(
    relations: &MaddRelations,
    budget: &SearchBudget,
) -> Result<(DiscoveryOutcome, SolveReport), String> {
    let transition = SemanticTransition::new(
        relations.decoded_inner.clone(),
        vec![Quantity::value(format!(
            "{}@{}",
            relations.carry_pair[0], relations.inner_extent
        ))],
    )
    .map_err(|_| "the decoded inner summary is not an admissible transition".to_string())?;
    let basis = decoded_basis(relations);
    let target = ArithmeticRelation::new(
        relations.remainder_in.clone(),
        vec![
            LocalEquation::new("decoded per-pass step", relations.step.clone()),
            LocalEquation::new("decoded inner summary", relations.inner_summary.clone()),
        ],
    );
    Ok(ExactInverseTelescoper::new().discover_with_report(&transition, &target, &basis, budget))
}

/// The admissible correction basis, reconstructed from the decoded relations.
///
/// This mirrors the XCII.175 basis exactly: the accumulator words, the carried
/// low/high pair, the destination limb before and after the store, the partial
/// sum, and the memory-array quantity `Z_k`.  It deliberately omits `R` and the
/// positional term, which are the directions the probe must account for.
fn decoded_basis(relations: &MaddRelations) -> AdmissibleBasis {
    let mut elements = Vec::new();
    for (index, word) in relations.accumulator.iter().enumerate() {
        elements.push(BasisElement::semantic(
            format!("accumulator word {}", index + 1),
            single(word.clone()),
        ));
    }
    elements.push(BasisElement::semantic(
        "carried entry low",
        single(Quantity::value(relabelled(relations, 0))),
    ));
    elements.push(BasisElement::semantic(
        "carried entry high",
        single(Quantity::value(relabelled(relations, 1))),
    ));
    elements.push(BasisElement::semantic(
        "destination limb (old)",
        single(Quantity::value(format!(
            "{}[{}]",
            relations.store_base, relations.outer_index
        ))),
    ));
    elements.push(BasisElement::semantic(
        "destination limb (new)",
        single(Quantity::value(format!(
            "{}[{}]'",
            relations.store_base, relations.outer_index
        ))),
    ));
    elements.push(BasisElement::semantic(
        "partial sum",
        single(relations.contribution.clone()),
    ));
    elements.push(BasisElement::semantic(
        "memory-array quantity",
        single(Quantity::value("Z_k")),
    ));
    AdmissibleBasis::new(elements)
}

/// The discovery symbol a decoded carried word `carry_pair[i]@0` relabels to.
fn relabelled(relations: &MaddRelations, which: usize) -> String {
    let from = format!("{}@0", relations.carry_pair[which]);
    relations
        .derivation
        .relabelling
        .iter()
        .find(|(source, _)| source == &from)
        .map(|(_, target)| target.clone())
        .unwrap_or(from)
}

fn single(quantity: Quantity) -> LinearEquation {
    let mut equation = LinearEquation::zero();
    equation.add_term(quantity, BasePoly::constant(1));
    equation
}

// ---------------------------------------------------------------------------
// The frame arms
// ---------------------------------------------------------------------------

fn frame_arm(
    id: ArmId,
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
    config: DiscoveryConfig,
) -> AblationArm {
    let Some((system, target)) = madd_frame(outer, inner) else {
        return AblationArm::unsupported(
            id,
            budget,
            "the decoded chain has no symbolic weighted direction, so the exponential ghost cannot be introduced",
        );
    };
    let result = system.discover_with(&target, budget, config);
    let generators = result.generators.iter().map(Monomial::render).collect();
    let residual_directions = directions(&result.residual);
    let (status, path) = match &result.outcome {
        DiscoveryOutcome::Unsupported | DiscoveryOutcome::BudgetExhausted => (None, None),
        _ => {
            let report = frame_report(&system, &target, budget);
            (Some(report.status), Some(report.path))
        }
    };
    AblationArm {
        id,
        outcome: result.outcome,
        status,
        path,
        residual_directions,
        generators,
        budget: budget.max_steps,
        reason: result.reason,
    }
}

/// Re-run the exact solve the frame discovery performed, to record its
/// status/path independently of the outcome it produced.
fn frame_report(
    system: &FrameSystem,
    target: &LinearEquation,
    budget: &SearchBudget,
) -> SolveReport {
    let residual = system.reduce_all(&system.difference(target));
    let generators = system.residual_generators(&residual);
    let columns: Vec<LinearEquation> = generators
        .iter()
        .map(|generator| {
            let mut relation = LinearEquation::zero();
            relation.add_monomial(generator.clone(), BasePoly::constant(1));
            system.reduce_all(&system.difference(&relation))
        })
        .collect();
    solve_complete(&residual, &columns, budget)
}

fn directions(relation: &LinearEquation) -> Vec<String> {
    relation
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.render())
        .collect()
}

//! The deconfounded, equal-budget 2×2×2 ablation for the residual-directed
//! `madd` discovery (T11.42.2).
//!
//! The historical XCII.187 ablation was a 2×2 that varied the exponential ghost
//! `W` and the monomial keys, but the two no-ghost arms did **not** run the
//! modern discovery: they reconstructed the older pre-store remainder probe over
//! a hand-built basis.  Three things therefore varied between the arms — the
//! frame form, the ghost, and the monomial keys — not two, and on the modern
//! decoded input the remainder run reports `Candidate`.  This module replaces
//! that confound with an explicit **2×2×2**:
//!
//! | lever | values |
//! |---|---|
//! | frame form | [`FrameForm::PreStoreSplit`] (relation (1) `Z_k = B^k*z_k + R`) vs [`FrameForm::Difference`] (`Z' = Z + W*z_new − W*z_old`) |
//! | ghost `W` | on / off |
//! | monomial keys | degree 2 / degree 1 |
//!
//! All eight arms run on the **same** modern decoded input
//! ([`super::decoded_madd_relations`] from the real `outer`/`inner`) at the same
//! [`SearchBudget`], and they differ only in the three lever bits recorded in
//! [`ArmId`].  There is no reconstructed probe anywhere in the construction
//! path:
//!
//! * the **pre-store** form calls the modern
//!   [`super::discover_madd_remainder_with`] — the same decoded relations, the
//!   same exact telescoper, and the same admitted partition/decode facts that
//!   make relation (1) a derivation rather than an obstruction; the
//!   [`DiscoveryConfig`] is threaded to the frame correction;
//! * the **difference** form calls [`super::madd_frame`] and
//!   [`super::FrameSystem::discover_with`] under the same configured levers.
//!
//! Each arm records its own outcome, the solver status/path where the run
//! exposes one, the residual directions, the generators, the residual/target
//! atoms, the fact/basis providers, the monomial keys with their degree, the
//! budget, the shared input fingerprint, and the construction path.  Nothing
//! here runs the kernel: an outcome is a proposal or an obstruction over the
//! supplied basis, never an impossibility proof.

use super::{
    decoded_madd_relations, discover_madd_remainder_with, madd_frame, render_relation,
    solve_complete, BasePoly, CertifiedFact, DiscoveryConfig, DiscoveryOutcome, FactOrigin,
    FrameSystem, LinearEquation, MaddRelations, Monomial, OuterComposition, SearchBudget,
    SolvePath, SolveReport, SolveStatus, Summation,
};

/// How the destination-array update is stated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameForm {
    /// Relation (1), the pre-store split `Z_k = B^k*z_k + R`, derived by the
    /// modern remainder discovery from the admitted partition and decode facts.
    PreStoreSplit,
    /// The frame as a difference `Z' = Z + W*z_new − W*z_old`.  The frame is
    /// defined from the exponential ghost, so a run with the ghost off is
    /// refused as `Unsupported` rather than silently unweighted.
    Difference,
}

impl FrameForm {
    /// A stable label for the receipt.
    pub fn label(self) -> &'static str {
        match self {
            FrameForm::PreStoreSplit => "pre-store split",
            FrameForm::Difference => "frame difference",
        }
    }
}

/// The identity of one arm: exactly the three lever bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmId {
    /// Which frame form the arm uses.
    pub frame_form: FrameForm,
    /// Whether the exponential ghost `W` is available.
    pub ghost: bool,
    /// Whether monomial keys of degree 2 are admitted (`false` restricts to
    /// degree 1).
    pub monomials: bool,
}

impl ArmId {
    /// All eight lever combinations, in a fixed pre-registered order: the frame
    /// form outermost, the ghost next, the monomial keys innermost.
    pub fn all() -> Vec<ArmId> {
        let mut arms = Vec::with_capacity(8);
        for frame_form in [FrameForm::PreStoreSplit, FrameForm::Difference] {
            for ghost in [false, true] {
                for monomials in [false, true] {
                    arms.push(ArmId {
                        frame_form,
                        ghost,
                        monomials,
                    });
                }
            }
        }
        arms
    }

    /// A compact label naming all three bits, for the receipt and the tests.
    pub fn label(self) -> String {
        format!(
            "{}, ghost={}, monomials={}",
            self.frame_form.label(),
            self.ghost,
            self.monomials
        )
    }

    /// The four XCII.187 arms, kept as named constants so a caller can refer to
    /// the historical corners.  All four are members of [`ArmId::all`].
    #[allow(non_upper_case_globals)]
    pub const A0NoGhostNoMonomials: ArmId = ArmId {
        frame_form: FrameForm::PreStoreSplit,
        ghost: false,
        monomials: false,
    };
    /// The difference form with the ghost and no monomial keys.
    #[allow(non_upper_case_globals)]
    pub const A1GhostNoMonomials: ArmId = ArmId {
        frame_form: FrameForm::Difference,
        ghost: true,
        monomials: false,
    };
    /// The pre-store form with monomial keys and no ghost.
    #[allow(non_upper_case_globals)]
    pub const A2NoGhostMonomials: ArmId = ArmId {
        frame_form: FrameForm::PreStoreSplit,
        ghost: false,
        monomials: true,
    };
    /// The difference form with the ghost and monomial keys.
    #[allow(non_upper_case_globals)]
    pub const A3GhostAndMonomials: ArmId = ArmId {
        frame_form: FrameForm::Difference,
        ghost: true,
        monomials: true,
    };
}

/// The construction path recorded on every arm.  It names the modern function,
/// never the historical probe.
const PRESTORE_CONSTRUCTION: &str =
    "pre-store split: discover_madd_remainder_with (modern decoded relations, exact telescoper)";
const DIFFERENCE_CONSTRUCTION: &str = "frame difference: madd_frame + FrameSystem::discover_with";

/// One arm's measured result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AblationArm {
    /// The three lever bits.
    pub id: ArmId,
    /// The discovery outcome of the arm's own form.  `Candidate` carries its
    /// [`super::DiscoveryBranch`]; `Obstruction` carries the residual and the
    /// missing directions.
    pub outcome: DiscoveryOutcome,
    /// The exact solver's status when the run exposed one; `None` when no solve
    /// ran or the modern remainder API did not return a report.
    pub status: Option<SolveStatus>,
    /// The path the solver took; `None` alongside `status`.
    pub path: Option<SolvePath>,
    /// The residual's monomials, rendered.  For an obstruction these are the
    /// directions the supplied basis did not cover; for a solved run they are
    /// the atoms of the form the run derived.
    pub residual_directions: Vec<String>,
    /// The generator monomials the residual proposed, rendered.
    pub generators: Vec<String>,
    /// The residual/target atoms, rendered (the linear form the arm is about).
    pub atoms: Vec<String>,
    /// The fact/basis labels that supplied the arm's atoms: the decomposition
    /// labels for a pre-store candidate, the frame facts for a difference run.
    pub providers: Vec<String>,
    /// The monomial keys the arm considered, rendered with their degree.
    pub monomials: Vec<String>,
    /// The `max_steps` budget, recorded on every arm.
    pub budget: usize,
    /// The shared decoded-input fingerprint, identical on every arm.
    pub input: String,
    /// The construction path, including the three lever bits.
    pub construction: String,
    /// Why an arm could not be constructed or a run was `Unsupported`.
    pub reason: Option<String>,
}

/// Run the eight arms of the 2×2×2 at equal budget on the same decoded
/// `outer`/`inner` inputs.
///
/// The arms are returned in [`ArmId::all`] order.
pub fn run_madd_ablation(
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
) -> Vec<AblationArm> {
    let relations = decoded_madd_relations(outer, inner);
    let input = match &relations {
        Some(relations) => input_fingerprint(relations),
        None => "<no decoded madd relations>".to_string(),
    };
    ArmId::all()
        .into_iter()
        .map(|id| {
            let config = DiscoveryConfig::ablated(id.ghost, id.monomials);
            match id.frame_form {
                FrameForm::PreStoreSplit => prestore_arm(id, outer, inner, budget, config, &input),
                FrameForm::Difference => difference_arm(id, outer, inner, budget, config, &input),
            }
        })
        .collect()
}

/// A canonical fingerprint of the decoded relations every arm runs on.
fn input_fingerprint(relations: &MaddRelations) -> String {
    [
        render_relation(&relations.remainder_in, &[]),
        render_relation(&relations.remainder_out, &[]),
        render_relation(&relations.carrier_in, &[]),
        render_relation(&relations.carrier_out, &[]),
        render_relation(&relations.weighted, &[]),
        render_relation(&relations.step, &[]),
        render_relation(&relations.inner_summary, &[]),
    ]
    .join(" | ")
}

// ---------------------------------------------------------------------------
// The pre-store split form: the modern remainder discovery
// ---------------------------------------------------------------------------

fn prestore_arm(
    id: ArmId,
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
    config: DiscoveryConfig,
    input: &str,
) -> AblationArm {
    let Some(discovery) = discover_madd_remainder_with(outer, inner, budget, config) else {
        return AblationArm::unsupported(
            id,
            budget,
            config,
            input,
            PRESTORE_CONSTRUCTION,
            "the decoded chain does not determine the madd relations (decoded_madd_relations returned None)",
        );
    };
    let outcome = discovery.remainder.clone();
    let target = &discovery.relations.remainder_in;
    let residual_directions = match &outcome {
        DiscoveryOutcome::Obstruction { residual, .. } => {
            residual.directions().iter().map(Monomial::render).collect()
        }
        _ => directions(target),
    };
    let providers = match &discovery.remainder {
        DiscoveryOutcome::Candidate { decomposition, .. } => decomposition
            .iter()
            .map(|term| term.label.clone())
            .collect(),
        _ => Vec::new(),
    };
    AblationArm {
        id,
        outcome,
        // The modern remainder API returns the split outcome but not the
        // telescoper's solve report, so status/path are not available here.
        status: None,
        path: None,
        residual_directions,
        generators: Vec::new(),
        atoms: directions(target),
        providers,
        monomials: keys(target),
        budget: budget.max_steps,
        input: input.to_string(),
        construction: format!("{PRESTORE_CONSTRUCTION} [{}]", config_label(config)),
        reason: None,
    }
}

// ---------------------------------------------------------------------------
// The frame-as-difference form
// ---------------------------------------------------------------------------

fn difference_arm(
    id: ArmId,
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
    config: DiscoveryConfig,
    input: &str,
) -> AblationArm {
    let Some((system, target)) = madd_frame(outer, inner) else {
        return AblationArm::unsupported(
            id,
            budget,
            config,
            input,
            DIFFERENCE_CONSTRUCTION,
            "the decoded chain has no symbolic weighted direction, so the exponential ghost cannot be introduced",
        );
    };
    let result = system.discover_with(&target, budget, config);
    let generators = result.generators.iter().map(Monomial::render).collect();
    let form = if result.residual.is_zero() {
        &target
    } else {
        &result.residual
    };
    let residual_directions = directions(form);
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
        atoms: directions(form),
        providers: system.facts.facts().iter().map(describe_fact).collect(),
        monomials: result
            .generators
            .iter()
            .map(|monomial| format!("{} (degree {})", monomial.render(), monomial.degree()))
            .collect(),
        budget: budget.max_steps,
        input: input.to_string(),
        construction: format!("{DIFFERENCE_CONSTRUCTION} [{}]", config_label(config)),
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

/// A description of one frame fact and the quantity it defines.
fn describe_fact(fact: &CertifiedFact) -> String {
    let origin = match &fact.origin {
        FactOrigin::Instruction { mnemonic } => format!("instruction {mnemonic}"),
        FactOrigin::Derived => "derived".to_string(),
    };
    match &fact.defines {
        Some(defines) => format!("{origin} defines {}", defines.render()),
        None => origin,
    }
}

/// The rendered monomials of a relation (its support), in order.
fn directions(relation: &LinearEquation) -> Vec<String> {
    relation
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.render())
        .collect()
}

/// The rendered monomial keys of a relation with their degree (the monomial-key
/// lever made observable in the record).
fn keys(relation: &LinearEquation) -> Vec<String> {
    relation
        .terms()
        .iter()
        .map(|(monomial, _)| format!("{} (degree {})", monomial.render(), monomial.degree()))
        .collect()
}

impl AblationArm {
    fn unsupported(
        id: ArmId,
        budget: &SearchBudget,
        config: DiscoveryConfig,
        input: &str,
        construction: &str,
        reason: impl Into<String>,
    ) -> AblationArm {
        AblationArm {
            id,
            outcome: DiscoveryOutcome::Unsupported,
            status: None,
            path: None,
            residual_directions: Vec::new(),
            generators: Vec::new(),
            atoms: Vec::new(),
            providers: Vec::new(),
            monomials: Vec::new(),
            budget: budget.max_steps,
            input: input.to_string(),
            construction: format!("{construction} [{}]", config_label(config)),
            reason: Some(reason.into()),
        }
    }
}

/// The three-bit lever label for a [`DiscoveryConfig`].
fn config_label(config: DiscoveryConfig) -> String {
    format!(
        "ghost={}, max_degree={}",
        config.exponential_ghost, config.max_degree
    )
}

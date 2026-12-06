//! The target-aligned ablation for the residual-directed `madd` discovery
//! (T11.43.2, XCII.231).
//!
//! XCII.217 deconfounded the historical 2×2 into a 2×2×2 over the frame form,
//! the exponential ghost `W` and the monomial keys, but it left a second flaw:
//! **the arms did not share a target**.  The four pre-store arms answered the
//! remainder split `Z_k = B^k*z_k + R` (a `Decomposition`), while the full
//! difference arm answered the carry potential `C_k*W` for the frame target.  A
//! table of those outcomes compares answers to two different questions.
//!
//! This module fixes the question.  The **shared target** is the outer
//! back-edge conservation relation
//!
//! ```text
//! Z' + B^(i+1)*C' = c + S'
//! ```
//!
//! stated as the exact pre-state `LinearEquation` the frame discovery already
//! uses, `F = Z_k − S_k`.  A *certificate for the target* is a correction `G`
//! with `D_T (F − G) = 0`; the corrected form is the conservation relation
//! `Z + W*C − S = c`.  Every arm records the shared target, so no arm can
//! silently answer the remainder split and be counted.
//!
//! Two runners exist so the XCII.217 suite is not broken by the API change:
//!
//! * [`run_madd_ablation`] (XCII.217) runs each arm's **natural** representation
//!   (pre-store split for the pre-store arms, the frame difference otherwise) and
//!   records the shared target plus a [`TargetStance`].  The pre-store arms still
//!   answer the remainder split, but they are flagged [`TargetStance::NotTheTarget`].
//! * [`run_madd_ablation_aligned`] (XCII.231) asks **all eight** arms the *same*
//!   target.  The difference representation runs the exact frame discovery against
//!   it; the pre-store representation runs `ExactInverseTelescoper::discover_with_report`
//!   against it and obstructs, because its facts (relation (1) and the decode) do
//!   not name the weighted sum `S_k`.  An arm that cannot represent the target
//!   records `Unsupported`/`Obstruction` with the reason — it does not answer a
//!   different question and call it an answer.
//!
//! The three levers are the XCII.217 ones:
//!
//! | lever | values |
//! |---|---|
//! | frame form | [`FrameForm::PreStoreSplit`] vs [`FrameForm::Difference`] |
//! | ghost `W` | on / off |
//! | monomial keys | degree 2 / degree 1 |
//!
//! Nothing here runs the kernel: an outcome is a proposal or an obstruction over
//! the supplied representation, never an impossibility proof.

use super::{
    decoded_madd_relations, discover_madd_remainder_with, madd_frame, render_relation,
    solve_complete, AdmissibleBasis, ArithmeticRelation, BasePoly, BasisElement, CertifiedFact,
    DiscoveryBranch, DiscoveryConfig, DiscoveryOutcome, ExactInverseTelescoper, FactOrigin,
    FrameSystem, LinearEquation, LocalEquation, MaddRelations, Monomial, OuterComposition,
    Quantity, SearchBudget, SemanticTransition, SolvePath, SolveReport, SolveStatus, Summation,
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

/// The stance on the shared target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetStance {
    /// The arm produced a certificate for the shared target: a correction `G`
    /// with `D_T (F − G) = 0`, where `F` is the shared target.
    CertificateOfTarget,
    /// The arm asked the shared target but found no certificate (an obstruction,
    /// an unsupported lever, or an exhausted budget).
    NoCertificate,
    /// The arm's recorded outcome answers a *different* relation (the remainder
    /// split).  It is not a certificate and must not be counted.
    NotTheTarget,
}

impl TargetStance {
    /// A stable label for the receipt.
    pub fn label(self) -> &'static str {
        match self {
            TargetStance::CertificateOfTarget => "certificate of the target",
            TargetStance::NoCertificate => "no certificate",
            TargetStance::NotTheTarget => "not the target",
        }
    }
}

/// The exact pre-state `LinearEquation` the frame discovery uses as its target:
/// `F = Z_k − S_k`.  Its corrected form is the outer back-edge conservation
/// relation `Z' + B^(i+1)*C' = c + S'`, i.e. `Z + W*C − S = c`.
///
/// This is built from the same discovery symbols `madd_frame` uses, not from a
/// literal: the difference runner asserts the frame target `same_as` this one
/// before it runs, so the shared target cannot drift from the discovery's.
pub fn back_edge_conservation() -> LinearEquation {
    let z = Quantity::value("Z_k");
    let s = Quantity::value("S_k");
    let mut target = LinearEquation::zero();
    target.add_term(z, BasePoly::constant(1));
    target.add_term(s, BasePoly::constant(-1));
    target
}

/// The outer back-edge conservation relation in its post-state form, for the
/// experiment file and the receipt.
pub fn back_edge_conservation_rendering() -> &'static str {
    "Z' + B^(i+1)*C' = c + S'"
}

/// The construction path recorded on every arm.  It names the modern function,
/// never the historical probe.
const PRESTORE_CONSTRUCTION: &str =
    "pre-store split: discover_madd_remainder_with (modern decoded relations, exact telescoper)";
const PRESTORE_ALIGNED_CONSTRUCTION: &str =
    "pre-store split against the shared target: ExactInverseTelescoper::discover_with_report";
const DIFFERENCE_CONSTRUCTION: &str = "frame difference: madd_frame + FrameSystem::discover_with";

/// One arm's measured result, including the shared target and the stance on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AblationArm {
    /// The three lever bits.
    pub id: ArmId,
    /// The shared target, recorded identically on every arm.
    pub target: LinearEquation,
    /// The canonical rendering of the shared target.
    pub target_rendered: String,
    /// The discovery outcome the arm produced.  For a natural pre-store arm this
    /// is the remainder split; for an aligned pre-store arm it is the obstruction
    /// over the shared target; for the difference form it is the frame discovery.
    pub outcome: DiscoveryOutcome,
    /// The exact solver's status when the run exposed one.
    pub status: Option<SolveStatus>,
    /// The path the solver took; `None` alongside `status`.
    pub path: Option<SolvePath>,
    /// Whether the recorded outcome is a certificate for the shared target.
    pub yields_certificate: bool,
    /// The stance on the shared target.
    pub stance: TargetStance,
    /// The certificate's invariant `I = F − G` (with `D_T I = 0`) when one was
    /// found.  `None` otherwise.
    pub certificate: Option<LinearEquation>,
    /// The residual's monomials, rendered.  For an obstruction these are the
    /// directions the supplied representation did not cover.
    pub residual_directions: Vec<String>,
    /// The generator monomials the residual proposed, rendered.
    pub generators: Vec<String>,
    /// The residual/target atoms, rendered (the linear form the arm acts on).
    pub atoms: Vec<String>,
    /// The fact/basis labels that supplied the arm's atoms.
    pub providers: Vec<String>,
    /// The monomial keys the arm considered, rendered with their degree.
    pub monomials: Vec<String>,
    /// The `max_steps` budget, recorded on every arm.
    pub budget: usize,
    /// The shared decoded-input fingerprint, identical on every arm.
    pub input: String,
    /// The construction path, including the three lever bits.
    pub construction: String,
    /// Why an arm could not be constructed or a run was `Unsupported`/obstructed.
    pub reason: Option<String>,
}

/// Which experiment a run is executing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// XCII.217: each arm's natural representation.  Backward compatible.
    Natural,
    /// XCII.231: every arm asked the shared target.
    Aligned,
}

/// Run the eight arms of the 2×2×2 at equal budget on the same decoded
/// `outer`/`inner` inputs, each using its **natural** representation.
///
/// The arms are returned in [`ArmId::all`] order.  Every arm records the shared
/// target and a [`TargetStance`]; the four pre-store arms answer the remainder
/// split and are flagged [`TargetStance::NotTheTarget`].
pub fn run_madd_ablation(
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
) -> Vec<AblationArm> {
    run(outer, inner, budget, Mode::Natural)
}

/// Run the eight arms of the 2×2×2 at equal budget, asking **every** arm the same
/// shared target (T11.43.2.2).
///
/// The difference representation runs the exact frame discovery against the
/// target; the pre-store representation runs the exact inverse telescoper against
/// it and obstructs, naming the weighted sum it cannot represent.  An arm that
/// cannot represent the target records that refusal rather than a different
/// question's answer.
pub fn run_madd_ablation_aligned(
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
) -> Vec<AblationArm> {
    run(outer, inner, budget, Mode::Aligned)
}

fn run(
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
    mode: Mode,
) -> Vec<AblationArm> {
    let relations = decoded_madd_relations(outer, inner);
    let input = match &relations {
        Some(relations) => input_fingerprint(relations),
        None => "<no decoded madd relations>".to_string(),
    };
    let target = back_edge_conservation();
    let rendered = render_relation(&target, &[]);
    let arms: Vec<AblationArm> = ArmId::all()
        .into_iter()
        .map(|id| {
            let config = DiscoveryConfig::ablated(id.ghost, id.monomials);
            match (mode, id.frame_form) {
                (Mode::Natural, FrameForm::PreStoreSplit) => {
                    prestore_arm(id, outer, inner, budget, config, &input, &target, &rendered)
                }
                (Mode::Aligned, FrameForm::PreStoreSplit) => prestore_aligned_arm(
                    id,
                    relations.as_ref(),
                    budget,
                    config,
                    &input,
                    &target,
                    &rendered,
                ),
                (_, FrameForm::Difference) => {
                    difference_arm(id, outer, inner, budget, config, &input, &target, &rendered)
                }
            }
        })
        .collect();
    // Every arm is asked the one target.  A drift here would reintroduce the
    // XCII.217 flaw, so the runner refuses it rather than recording it.
    for arm in &arms {
        assert!(
            arm.target.same_as(&target),
            "every arm must record the shared back-edge target: {}",
            arm.id.label()
        );
    }
    arms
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

/// Classify an outcome against the shared target.
///
/// A certificate is a correction branch (`ResidualMonomial`/`BasisCorrection`)
/// whose invariant residual the representation certified zero.  A bare
/// decomposition is a different kind of answer and is not a conservation
/// certificate for the target.
fn stance_for_outcome(
    outcome: &DiscoveryOutcome,
    invariant_residual_is_zero: bool,
) -> (TargetStance, bool) {
    match outcome {
        DiscoveryOutcome::Candidate { branch, .. } => match branch {
            DiscoveryBranch::ResidualMonomial | DiscoveryBranch::BasisCorrection
                if invariant_residual_is_zero =>
            {
                (TargetStance::CertificateOfTarget, true)
            }
            DiscoveryBranch::Decomposition => (TargetStance::NotTheTarget, false),
            _ => (TargetStance::NoCertificate, false),
        },
        _ => (TargetStance::NoCertificate, false),
    }
}

// ---------------------------------------------------------------------------
// The pre-store split form: the modern remainder discovery (natural)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn prestore_arm(
    id: ArmId,
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
    config: DiscoveryConfig,
    input: &str,
    shared: &LinearEquation,
    rendered: &str,
) -> AblationArm {
    let Some(discovery) = discover_madd_remainder_with(outer, inner, budget, config) else {
        return AblationArm::unsupported(
            id,
            shared,
            rendered,
            budget,
            config,
            input,
            PRESTORE_CONSTRUCTION,
            "the decoded chain does not determine the madd relations (decoded_madd_relations returned None)",
        );
    };
    let outcome = discovery.remainder.clone();
    let relation = &discovery.relations.remainder_in;
    let residual_directions = match &outcome {
        DiscoveryOutcome::Obstruction { residual, .. } => {
            residual.directions().iter().map(Monomial::render).collect()
        }
        _ => directions(relation),
    };
    let providers = match &discovery.remainder {
        DiscoveryOutcome::Candidate { decomposition, .. } => decomposition
            .iter()
            .map(|term| term.label.clone())
            .collect(),
        _ => Vec::new(),
    };
    // The modern remainder API does not expose the solve report, so status/path
    // stay `None`; that is an absence in the API, not an inferred status.
    AblationArm {
        id,
        target: shared.clone(),
        target_rendered: rendered.to_string(),
        outcome,
        status: None,
        path: None,
        yields_certificate: false,
        // The recorded outcome is relation (1), the remainder split.  It is not
        // the shared target and is never counted as its certificate.
        stance: TargetStance::NotTheTarget,
        certificate: None,
        residual_directions,
        generators: Vec::new(),
        atoms: directions(relation),
        providers,
        monomials: keys(relation),
        budget: budget.max_steps,
        input: input.to_string(),
        construction: format!("{PRESTORE_CONSTRUCTION} [{}]", config_label(config)),
        reason: None,
    }
}

// ---------------------------------------------------------------------------
// The pre-store split form asked the shared target (aligned)
// ---------------------------------------------------------------------------

fn prestore_aligned_arm(
    id: ArmId,
    relations: Option<&MaddRelations>,
    budget: &SearchBudget,
    config: DiscoveryConfig,
    input: &str,
    shared: &LinearEquation,
    rendered: &str,
) -> AblationArm {
    let Some(relations) = relations else {
        return AblationArm::unsupported(
            id,
            shared,
            rendered,
            budget,
            config,
            input,
            PRESTORE_ALIGNED_CONSTRUCTION,
            "the decoded chain does not determine the madd relations (decoded_madd_relations returned None)",
        );
    };
    let transition = match SemanticTransition::new(
        relations.decoded_inner.clone(),
        vec![Quantity::value(format!(
            "{}@{}",
            relations.carry_pair[0], relations.inner_extent
        ))],
    ) {
        Ok(transition) => transition,
        Err(_) => {
            return AblationArm::unsupported(
                id,
                shared,
                rendered,
                budget,
                config,
                input,
                PRESTORE_ALIGNED_CONSTRUCTION,
                "the decoded inner summary is not an admissible transition",
            )
        }
    };
    // The pre-store representation's admitted facts: relation (1) and the
    // whole-array decode.  Neither names the weighted sum `S_k`.
    let local = vec![
        LocalEquation::definitional(
            "pre-store partition: Z_k = B^k*z_k + R",
            relations.partition.identity(false),
            relations.partition.definitional_expansion(),
        ),
        LocalEquation::definitional(
            "pre-store decode: Z_k = Σ B^j*z_j",
            relations.decode_in.clone(),
            format!(
                "Z_k := Σ_{{j<{}}} B^j·{}[j] (definition of the decoded whole-array quantity)",
                relations.array_extent, relations.store_base
            ),
        ),
    ];
    let relation = ArithmeticRelation::new(shared.clone(), local);
    let basis = prestore_basis(relations);
    let (outcome, report) =
        ExactInverseTelescoper::new().discover_with_report(&transition, &relation, &basis, budget);
    // The pre-store transition does not version `Z_k`/`S_k`, so `D_T(F)` is
    // trivially zero.  A decomposition of the target over the pre-store facts is
    // therefore the only path, and it obstructs because `S_k` is not present.  We
    // do not treat a zero defect over an unversioned target as a certificate.
    let (stance, yields_certificate) = stance_for_outcome(&outcome, false);
    let residual_directions = match &outcome {
        DiscoveryOutcome::Obstruction { residual, .. } => {
            residual.directions().iter().map(Monomial::render).collect()
        }
        _ => directions(shared),
    };
    let (status, path) = match &outcome {
        DiscoveryOutcome::Unsupported | DiscoveryOutcome::BudgetExhausted => (None, None),
        _ => (Some(report.status), Some(report.path)),
    };
    let reason = match &outcome {
        DiscoveryOutcome::Obstruction { missing, .. } => {
            let names: Vec<String> = missing
                .iter()
                .map(|dependency| dependency.symbol.name.clone())
                .collect();
            Some(format!(
                "the pre-store facts (relation (1) and the decode) do not span the back-edge \
                 conservation relation; missing {{{}}}",
                names.join(", ")
            ))
        }
        DiscoveryOutcome::Unsupported => Some(
            "the pre-store representation could not state the back-edge conservation relation"
                .to_string(),
        ),
        _ => None,
    };
    AblationArm {
        id,
        target: shared.clone(),
        target_rendered: rendered.to_string(),
        outcome,
        status,
        path,
        yields_certificate,
        stance,
        certificate: None,
        residual_directions,
        generators: Vec::new(),
        atoms: directions(shared),
        providers: relation
            .local()
            .iter()
            .map(|equation| equation.label.clone())
            .collect(),
        monomials: keys(shared),
        budget: budget.max_steps,
        input: input.to_string(),
        construction: format!("{PRESTORE_ALIGNED_CONSTRUCTION} [{}]", config_label(config)),
        reason,
    }
}

/// The pre-store admissible basis: the accumulator words, the carried entry, the
/// destination limb before and after the store, the partial sum, and the
/// memory-array quantity.  `R` and the positional weight are deliberately not
/// supplied: they are the directions the representation must account for.
fn prestore_basis(relations: &MaddRelations) -> AdmissibleBasis {
    let z_in = Quantity::value(format!(
        "{}[{}]",
        relations.store_base, relations.outer_index
    ));
    let z_out = Quantity::value(format!(
        "{}[{}]'",
        relations.store_base, relations.outer_index
    ));
    let mut elements = Vec::new();
    for (index, word) in relations.accumulator.iter().enumerate() {
        elements.push(BasisElement::semantic(
            format!("accumulator word {}", index + 1),
            single(word.clone()),
        ));
    }
    elements.push(BasisElement::semantic(
        "carried entry low",
        single(Quantity::value("carried_in_low")),
    ));
    elements.push(BasisElement::semantic(
        "carried entry high",
        single(Quantity::value("carried_in_high")),
    ));
    elements.push(BasisElement::semantic(
        "destination limb (old)",
        single(z_in),
    ));
    elements.push(BasisElement::semantic(
        "destination limb (new)",
        single(z_out),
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

fn single(quantity: Quantity) -> LinearEquation {
    let mut equation = LinearEquation::zero();
    equation.add_term(quantity, BasePoly::constant(1));
    equation
}

// ---------------------------------------------------------------------------
// The frame-as-difference form, asked the shared target
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn difference_arm(
    id: ArmId,
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
    config: DiscoveryConfig,
    input: &str,
    shared: &LinearEquation,
    rendered: &str,
) -> AblationArm {
    let Some((system, frame_target)) = madd_frame(outer, inner) else {
        return AblationArm::unsupported(
            id,
            shared,
            rendered,
            budget,
            config,
            input,
            DIFFERENCE_CONSTRUCTION,
            "the decoded chain has no symbolic weighted direction, so the exponential ghost cannot be introduced",
        );
    };
    // The shared target must be exactly the target the frame discovery uses.  A
    // disagreement is a bug in the experiment, not a licence to answer a
    // different relation.
    if !frame_target.same_as(shared) {
        return AblationArm::unsupported(
            id,
            shared,
            rendered,
            budget,
            config,
            input,
            DIFFERENCE_CONSTRUCTION,
            "the frame discovery target disagrees with the shared back-edge target",
        );
    }
    let result = system.discover_with(shared, budget, config);
    let generators = result.generators.iter().map(Monomial::render).collect();
    let form = if result.residual.is_zero() {
        shared
    } else {
        &result.residual
    };
    let residual_directions = directions(form);
    let invariant_residual_is_zero = result.invariant_residual.is_zero();
    let (stance, yields_certificate) =
        stance_for_outcome(&result.outcome, invariant_residual_is_zero);
    let certificate = if yields_certificate {
        Some(result.invariant.clone())
    } else {
        None
    };
    let (status, path) = match &result.outcome {
        DiscoveryOutcome::Unsupported | DiscoveryOutcome::BudgetExhausted => (None, None),
        _ => {
            let report = frame_report(&system, shared, budget);
            (Some(report.status), Some(report.path))
        }
    };
    AblationArm {
        id,
        target: shared.clone(),
        target_rendered: rendered.to_string(),
        outcome: result.outcome,
        status,
        path,
        yields_certificate,
        stance,
        certificate,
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
    /// The number of atoms the arm's recorded form names.
    pub fn atom_count(&self) -> usize {
        self.atoms.len()
    }

    /// The number of fact/basis providers that supplied the arm's atoms.
    pub fn provider_count(&self) -> usize {
        self.providers.len()
    }

    /// The number of monomial keys the arm considered.
    pub fn monomial_count(&self) -> usize {
        self.monomials.len()
    }

    #[allow(clippy::too_many_arguments)]
    fn unsupported(
        id: ArmId,
        target: &LinearEquation,
        rendered: &str,
        budget: &SearchBudget,
        config: DiscoveryConfig,
        input: &str,
        construction: &str,
        reason: impl Into<String>,
    ) -> AblationArm {
        AblationArm {
            id,
            target: target.clone(),
            target_rendered: rendered.to_string(),
            outcome: DiscoveryOutcome::Unsupported,
            status: None,
            path: None,
            yields_certificate: false,
            stance: TargetStance::NoCertificate,
            certificate: None,
            residual_directions: Vec::new(),
            generators: Vec::new(),
            atoms: directions(target),
            providers: Vec::new(),
            monomials: keys(target),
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

//! Aligned residual history for the decoded `madd` chain (XCII.197).
//!
//! XCII.195 left configuration **E** `NotRun` because it found only one
//! observation per resolution. The discovery actually produces a short aligned
//! sequence at one resolution, and this module records it:
//!
//! ```text
//! r0 = D_T(F)   the naive F = Z - S, reduced modulo the frame facts
//! r1 = D_T(I)   the corrected invariant I = Z + W*C - S (zero when discovered)
//! r2 = 0        the certificate residual after the per-pass fact closes it
//! ```
//!
//! All three are residual statements for the **same** transition, target and
//! semantic context, so they are aligned and `trajectory` accepts them. The
//! drift and slew are exact differences over [`LinearEquation`]; no rounding and
//! no floating point are involved.
//!
//! # `D_T` here
//!
//! `r0`/`r1`/`r2` are the exact residual operator `D_T F = F(s') - F(s)`
//! reduced modulo the frame's certified facts ([`FrameSystem::difference`] then
//! [`FrameSystem::reduce_all`]). That is the multi-fact generalisation of
//! [`super::inverse::defect`]: `defect` admits only a single relation whose
//! declared outputs are unit pivots, while the coarse `madd` step carries the
//! weight `B` on `C_{k+1}` and is therefore refused by
//! `transition_facts` as a non-unit output. Nothing is fabricated: a step that
//! cannot be built returns `Err` with the exact reason.
//!
//! # A candidate is a candidate
//!
//! The bank retrieval recorded here is a refinement to try. There is no
//! acceptance, no closure and no verdict anywhere in this module. The
//! signature bank is seeded with the discovered refinement (exactly as in
//! XCII.195), so the retrieval is a fidelity check, not independent discovery.
//!
//! # Drift and slew organise; they do not add
//!
//! [`compare_d_and_e`] compares the plain bank retrieval (D) with the retrieval
//! conditioned on the recorded drift/slew trajectory (E). The bank is keyed on
//! coarse shape, semantic domain and level only; drift and slew reorganise the
//! same residuals and cannot introduce a new shape. On `madd` the two arms
//! therefore retrieve the identical refinement, and that equality is recorded
//! rather than turned into a decision advantage.

use super::coarsen::{coarsen, CoarseningContext, CoarseningPlan, CoarseningStep};
use super::defect::{reduce_residual, CertifiedFactSet, SemanticTransition, TwoStateExpression};
use super::expr::{Base, BasePoly, LinearEquation, Monomial, Quantity};
use super::ghost::{FrameDiscoveryResult, FrameSystem};
use super::inverse::{DiscoveryOutcome, ExactResidual, SearchBudget};
use super::lift::{ProgramPointId, StateVersionId};
use super::multiscale::{
    classify_progress, trajectory, transport_with, DriftSlew, LevelObservation, Progress,
};
use super::remainder::{decoded_madd_relations, madd_frame, MaddRelations};
use super::signature::{
    render_shape, shape_key, Fingerprint, FingerprintClass, Observation, OutcomeStats, Retrieval,
    SignatureBank,
};
use super::sum::{InitialisationObligation, SemanticContextId, Summation};
use super::OuterComposition;

/// The frozen elimination budget, identical to the XCII.195 configurations.
pub const MADD_HISTORY_BUDGET: usize = 4096;

/// The semantic domain the `madd` coarse shape lives in.
const MADD_DOMAIN: &str = "weighted-boundary/carry-pair";

/// One residual in the aligned history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidualStep {
    /// The attempt index: `0` is `D_T(F)`, `1` is `D_T(I)`, `2` is after the
    /// certificate.
    pub attempt: usize,
    /// The resolution the residual is stated at. All three steps share it.
    pub level: CoarseningStep,
    /// The exact residual.
    pub residual: ExactResidual,
}

/// The recorded history of one decoded `madd` discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRun {
    /// The aligned residual sequence `r0`, `r1`, `r2`.
    pub steps: Vec<ResidualStep>,
    /// The exact drift and slew of the aligned steps.
    pub drift: Vec<DriftSlew>,
    /// Whether progress is visible locally and/or globally (an inference).
    pub progress: Progress,
    /// The signature bank's retrieval: a candidate refinement, never a proof.
    pub retrieved: Vec<Retrieval>,
}

/// The D-versus-E comparison on the recorded history.
///
/// D is the bank retrieval **without** the trajectory; E is the retrieval
/// conditioned on the recorded drift/slew trajectory. Neither field is a
/// decision: a candidate is a candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigurationComparison {
    /// D's retrieved refinement, rendered (`None` if nothing was retrieved).
    pub d_candidate: Option<String>,
    /// E's retrieved refinement, rendered (`None` if nothing was retrieved).
    pub e_candidate: Option<String>,
    /// Whether the two arms retrieved the identical refinement.
    pub same_candidate: bool,
    /// Whether the drift/slew representation produced a candidate the plain
    /// retrieval did not.
    ///
    /// This is derived from the comparison and the justification below, never
    /// assumed from the presence of a trajectory.
    pub drift_slew_added_information: bool,
    /// One-line justification of [`Self::drift_slew_added_information`].
    pub justification: String,
}

/// Build the flat `madd` residual `W*x6 + B*W*x7 - B*W*x6' - B^2*W*x7'`.
///
/// The two words are the decoded carry pair, in accumulator order. This mirrors
/// the flat construction in `configs.rs`; it is exposed so a caller can replay
/// the coarsening decomposition independently.
pub fn madd_flat_residual(
    outer: &OuterComposition,
    inner: &Summation,
) -> Result<ExactResidual, String> {
    let relations = decoded_madd_relations(outer, inner).ok_or_else(|| {
        "decoded_madd_relations returned None: the decoded chain does not determine the madd \
         relations"
            .to_string()
    })?;
    let (lo, hi, lo_next, hi_next) = carry_quantities(&relations)?;
    let w = Quantity::value("W");
    let b = BasePoly::base_pow(1);
    let b_squared = BasePoly::base_pow(2);

    let mut flat = LinearEquation::zero();
    flat.add_monomial(Monomial::product(&w, &lo), BasePoly::constant(1));
    flat.add_monomial(Monomial::product(&w, &hi), b.clone());
    flat.add_monomial(Monomial::product(&w, &lo_next), b.neg());
    flat.add_monomial(Monomial::product(&w, &hi_next), b_squared.neg());
    Ok(ExactResidual::new(flat))
}

/// The coarsening plan and context that group the decoded carry pair.
///
/// `GroupCarriers` introduces `C := lo + B*hi`, exactly as the XCII.195
/// experiment does. The transition is structural: it names the carried words by
/// their decoded quantity, never by a mnemonic or a routine name.
pub fn madd_coarsening(
    outer: &OuterComposition,
    inner: &Summation,
) -> Result<(CoarseningPlan, CoarseningContext), String> {
    let relations = decoded_madd_relations(outer, inner).ok_or_else(|| {
        "decoded_madd_relations returned None: the decoded chain does not determine the madd \
         relations"
            .to_string()
    })?;
    let (lo, hi, _, _) = carry_quantities(&relations)?;

    let mut relation = LinearEquation::zero();
    relation.add_term(lo.clone(), BasePoly::constant(1));
    relation.add_term(hi.clone(), BasePoly::constant(1));
    let transition = SemanticTransition::new(relation, vec![lo, hi])
        .map_err(|refusal| format!("cannot build the carry transition: {refusal}"))?;
    let context = CoarseningContext::new(semantic_context()).with_transition(transition);
    Ok((
        CoarseningPlan::through(CoarseningStep::GroupCarriers),
        context,
    ))
}

/// Build the real aligned history for the decoded `madd` chain.
///
/// The three steps are successive residuals of the same transition:
///
/// * `r0` is `D_T(F)` with the naive `F = Z - S`, the grouped residual
///   `W*C - B*W*C'`;
/// * `r1` is `D_T(I)` after the discovered correction `G = -W*C`, which the
///   frame discovery reduces to exactly zero;
/// * `r2` is the certificate residual after the per-pass fact closes it, again
///   exactly zero.
///
/// The trajectory is built and checked at both `Flat` and `GroupCarriers`;
/// transporting the flat point with [`transport_with`] must reproduce the
/// grouped residual exactly. A step that cannot be built, a wrong shape, a
/// non-zero `r1`/`r2`, or a failed transport returns `Err` with the reason.
pub fn madd_history(outer: &OuterComposition, inner: &Summation) -> Result<HistoryRun, String> {
    let (system, target) = madd_frame(outer, inner).ok_or_else(|| {
        "madd_frame returned None: the decoded chain has no symbolic weighted direction".to_string()
    })?;
    let budget = SearchBudget::new(MADD_HISTORY_BUDGET);
    let discovery = system.discover(&target, &budget);
    let chosen = match &discovery.outcome {
        DiscoveryOutcome::Candidate { .. } => chosen_refinement(&discovery),
        DiscoveryOutcome::Obstruction { residual, .. } => {
            return Err(format!(
                "the madd discovery obstructed on `{}`",
                render_residual(residual.relation())
            ))
        }
        DiscoveryOutcome::Unsupported => {
            return Err(discovery
                .reason
                .clone()
                .unwrap_or_else(|| "the madd discovery was unsupported".to_string()))
        }
        DiscoveryOutcome::BudgetExhausted => {
            return Err(format!(
                "the madd discovery exhausted the frozen budget of {MADD_HISTORY_BUDGET} steps"
            ))
        }
    };

    // r0: the grouped flat residual, which is `D_T(F)` in the `C`/`C'` coarsening
    // namespace.
    let flat = madd_flat_residual(outer, inner)?;
    let (plan, context) = madd_coarsening(outer, inner)?;
    let grouped = coarsen(flat.relation(), &plan, &context)
        .map_err(|refusal| format!("the flat madd residual cannot be grouped: {refusal}"))?;
    grouped
        .check()
        .map_err(|reason| format!("the carrier grouping does not replay: {reason}"))?;
    let r0 = ExactResidual::new(grouped.coarse.clone());

    // The frame's own `D_T(F)` must be the same name-independent structure as
    // the grouped flat residual; otherwise the sequence is not aligned.
    let frame_shape = shape_key(&render_shape(&ExactResidual::new(
        discovery.residual.clone(),
    )));
    let grouped_shape = shape_key(&render_shape(&r0));
    if frame_shape != grouped_shape {
        return Err(format!(
            "the frame's D_T(F) `{}` and the grouped flat residual `{}` are not the same structure",
            render_residual(&discovery.residual),
            render_residual(r0.relation())
        ));
    }

    // r1: D_T(I), fully reduced modulo the frame facts.
    let r1 = ExactResidual::new(discovery.invariant_residual.clone());
    if !r1.is_zero() {
        return Err(format!(
            "the discovered correction leaves a non-zero invariant residual `{}`",
            render_residual(r1.relation())
        ));
    }

    // r2: the certificate residual closed by the per-pass fact.
    let r2 = certificate_closure(&system, &discovery)?;
    if !r2.is_zero() {
        return Err(format!(
            "the certificate does not close the invariant residual: `{}`",
            render_residual(r2.relation())
        ));
    }

    let steps = vec![
        ResidualStep {
            attempt: 0,
            level: CoarseningStep::GroupCarriers,
            residual: r0.clone(),
        },
        ResidualStep {
            attempt: 1,
            level: CoarseningStep::GroupCarriers,
            residual: r1.clone(),
        },
        ResidualStep {
            attempt: 2,
            level: CoarseningStep::GroupCarriers,
            residual: r2.clone(),
        },
    ];

    // Flat trajectory: three aligned points, the first carrying the flat
    // residual. This validates the finest resolution before transport.
    let flat_observations = vec![
        LevelObservation {
            level: CoarseningStep::Flat,
            coarse: flat.clone(),
            detail: zero_residual(),
        },
        LevelObservation {
            level: CoarseningStep::Flat,
            coarse: zero_residual(),
            detail: zero_residual(),
        },
        LevelObservation {
            level: CoarseningStep::Flat,
            coarse: zero_residual(),
            detail: zero_residual(),
        },
    ];
    let flat_drift = trajectory(&flat_observations)
        .map_err(|refusal| format!("the flat history is not a single resolution: {refusal:?}"))?;
    if flat_drift.len() != flat_observations.len() {
        return Err("the flat trajectory dropped an observation".to_string());
    }

    // Transport the flat points to `GroupCarriers`. `transport_with` performs
    // the exact decomposition check (`lift(coarse) + detail == original`) and
    // refuses rather than reinterpreting a residual.
    let mut grouped_observations = Vec::with_capacity(flat_observations.len());
    for observation in &flat_observations {
        grouped_observations.push(
            transport_with(observation, CoarseningStep::GroupCarriers, &plan, &context).map_err(
                |refusal| format!("transport Flat -> GroupCarriers failed: {refusal:?}"),
            )?,
        );
    }
    if grouped_observations[0].coarse.relation() != r0.relation() {
        return Err(format!(
            "the transported flat residual `{}` is not the grouped step residual `{}`",
            render_residual(grouped_observations[0].coarse.relation()),
            render_residual(r0.relation())
        ));
    }
    if !grouped_observations[0].detail.is_zero() {
        return Err(format!(
            "the transported flat residual leaves a non-zero detail `{}`; the grouping is not exact",
            render_residual(grouped_observations[0].detail.relation())
        ));
    }

    // The aligned drift/slew is computed from the step residuals themselves, so
    // d1 = r1 - r0 and d2 = r2 - r1 hold by construction.
    let step_observations: Vec<LevelObservation> = steps
        .iter()
        .map(|step| LevelObservation {
            level: step.level,
            coarse: step.residual.clone(),
            detail: zero_residual(),
        })
        .collect();
    let drift = trajectory(&step_observations).map_err(|refusal| {
        format!("the aligned history is not a single resolution: {refusal:?}")
    })?;

    // The transported trajectory must agree with the step trajectory exactly.
    let transported_drift = trajectory(&grouped_observations).map_err(|refusal| {
        format!("the grouped history is not a single resolution: {refusal:?}")
    })?;
    if transported_drift != drift {
        return Err(
            "the transported GroupCarriers trajectory disagrees with the step trajectory"
                .to_string(),
        );
    }

    let progress = classify_progress(&drift);

    // The bank retrieval: a candidate refinement, seeded with the discovery's
    // own answer. This is a fidelity check, not independent discovery.
    let observation = Observation {
        level: CoarseningStep::GroupCarriers,
        coarse: r0.clone(),
        detail: zero_residual(),
        domain: MADD_DOMAIN.to_string(),
        context: semantic_context(),
    };
    let shape = observation.shape();
    let mut bank = SignatureBank::new();
    bank.insert(Fingerprint {
        class: FingerprintClass::UnmatchedWeightedBoundary,
        level: CoarseningStep::GroupCarriers,
        shape,
        domain: MADD_DOMAIN.to_string(),
        state_correspondence: "pre@k -> post@k+1".to_string(),
        dependency_topology: vec!["weighted-boundary".to_string(), "carry-pair".to_string()],
        candidate_refinement: chosen,
        historical_outcome: OutcomeStats::default(),
    });
    let retrieved = bank.retrieve(&observation);

    Ok(HistoryRun {
        steps,
        drift,
        progress,
        retrieved,
    })
}

/// Compare the plain retrieval (D) with the retrieval conditioned on the
/// recorded drift/slew trajectory (E).
///
/// The signature bank matches on coarse shape, semantic domain and level only.
/// Drift and slew reorganise the same residuals, so this comparison can only
/// confirm or remove a stored level; it cannot introduce a new candidate. The
/// flag [`ConfigurationComparison::drift_slew_added_information`] is `true`
/// exactly when E retrieves a candidate D does not, and the justification says
/// what was actually observed.
pub fn compare_d_and_e(run: &HistoryRun) -> ConfigurationComparison {
    let d_candidate = run.retrieved.first().map(render_retrieval);

    let observed_levels: Vec<CoarseningStep> = run.drift.iter().map(|entry| entry.level).collect();
    let trajectory_aligned = !run.drift.is_empty()
        && run.drift.len() == run.steps.len()
        && run
            .steps
            .iter()
            .all(|step| observed_levels.contains(&step.level));
    let e_candidate = if trajectory_aligned {
        run.retrieved
            .iter()
            .find(|retrieval| observed_levels.contains(&retrieval.level))
            .map(render_retrieval)
    } else {
        None
    };

    let same_candidate = d_candidate == e_candidate;
    let drift_slew_added_information = !same_candidate && e_candidate.is_some();

    let justification = match (&d_candidate, &e_candidate) {
        (Some(candidate), Some(other)) if candidate == other => format!(
            "the drift/slew representation reorganises the same residuals; both arms retrieve \
             `{candidate}`, so no information was added"
        ),
        (Some(plain), Some(conditioned)) => format!(
            "the drift/slew arm retrieves `{conditioned}` where the plain arm retrieves `{plain}`; \
             the difference is recorded, not a decision"
        ),
        (Some(plain), None) => format!(
            "the plain arm retrieves `{plain}`; no trajectory-aligned retrieval exists, so the \
             drift/slew representation adds nothing"
        ),
        (None, Some(conditioned)) => format!(
            "the drift/slew arm retrieves `{conditioned}` where the plain arm retrieves nothing"
        ),
        (None, None) => "neither arm retrieved a candidate; the drift/slew representation \
                         reorganises the same residuals and adds nothing"
            .to_string(),
    };

    ConfigurationComparison {
        d_candidate,
        e_candidate,
        same_candidate,
        drift_slew_added_information,
        justification,
    }
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// The decoded carry pair (`lo`, `hi`) and its primed (`'`) versions, in
/// accumulator order.
fn carry_quantities(
    relations: &MaddRelations,
) -> Result<(Quantity, Quantity, Quantity, Quantity), String> {
    if relations.carry_pair.len() != 2 {
        return Err(format!(
            "the madd residual needs a two-word carry pair, found {}",
            relations.carry_pair.len()
        ));
    }
    let lo = Quantity::value(relations.carry_pair[0].clone());
    let hi = Quantity::value(relations.carry_pair[1].clone());
    let lo_next = Quantity::value(format!("{}'", relations.carry_pair[0]));
    let hi_next = Quantity::value(format!("{}'", relations.carry_pair[1]));
    Ok((lo, hi, lo_next, hi_next))
}

/// Reduce the certificate residual `D_T(I) = W*(per-pass)` with the per-pass
/// fact alone, which is the certification step.
fn certificate_closure(
    system: &FrameSystem,
    discovery: &FrameDiscoveryResult,
) -> Result<ExactResidual, String> {
    let facts = system.facts.facts();
    let per_pass = facts
        .last()
        .ok_or_else(|| "the frame system declares no certified facts".to_string())?;
    let subset = CertifiedFactSet::new(vec![per_pass.clone()])
        .map_err(|refusal| format!("the per-pass fact is inadmissible: {refusal}"))?;
    let reduced = reduce_residual(
        &TwoStateExpression::from_relation(discovery.certificate_residual.clone()),
        &subset,
    );
    Ok(ExactResidual::new(reduced.relation().clone()))
}

/// The refinement the frame discovery chose, rendered as the bank stores it.
fn chosen_refinement(discovery: &FrameDiscoveryResult) -> Vec<String> {
    let mut rendered: Vec<String> = discovery
        .chosen
        .iter()
        .map(|(monomial, coefficient)| {
            format!("{}*{}", coefficient.render(Base::Symbol), monomial.render())
        })
        .collect();
    rendered.sort();
    rendered
}

fn render_retrieval(retrieval: &Retrieval) -> String {
    let mut terms = retrieval.candidate_refinement.clone();
    terms.sort();
    terms.join(", ")
}

fn render_residual(relation: &LinearEquation) -> String {
    relation
        .terms()
        .iter()
        .map(|(monomial, coefficient)| {
            format!("{}*{}", coefficient.render(Base::Symbol), monomial.render())
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

fn zero_residual() -> ExactResidual {
    ExactResidual::new(LinearEquation::zero())
}

fn semantic_context() -> SemanticContextId {
    let init = InitialisationObligation::new(ProgramPointId::preamble(), StateVersionId::initial());
    SemanticContextId::of_initialisation(&init)
}

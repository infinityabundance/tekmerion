//! The five-configuration `madd` experiment (XCII.195, TODO T11.41.9).
//!
//! The pre-registered experiment compares five ways of attacking the *same*
//! decoded `madd` conservation residual at one frozen budget:
//!
//! | id | configuration | how a correction is proposed |
//! |----|---------------|------------------------------|
//! | `A` | flat algebraic solver, no coarsening | solve the flat residual directly; nothing is grouped |
//! | `B` | coarsening + static inference | solve the coarse residual against a *supplied* coarse generator |
//! | `C` | coarsening + inverse telescoping | the XCII.179 residual-monomial rule |
//! | `D` | coarsening + signature matching | retrieve a stored refinement from the XCII.193 bank |
//! | `E` | full multiresolution | drift/slew over aligned observations |
//!
//! Every arm runs on the real decoded ARM `bignum_madd` chain through the same
//! exact algebra.  Nothing here runs the kernel: an outcome is a **proposal** or
//! an **obstruction**, never an acceptance.  `madd` is a known target, so this
//! experiment is *engineering*, not independent evidence (see
//! `research/experiments/five-configurations.md`).
//!
//! # What is measured
//!
//! Each [`ConfigurationResult`] records the frozen `budget`, the residual's
//! `atoms` / `providers` / `monomials` at the configuration's resolution, the
//! number of `human_interventions` (facts the harness *supplied* rather than
//! derived), and an optional `peak_memory_kb`.  Peak memory is `None`: the arms
//! run in one process, so a per-arm `VmHWM` cannot be attributed without
//! hand-typing a number the process did not report.
//!
//! # The cancellation danger
//!
//! A configuration can only report a candidate when its coarse residual is
//! non-zero, or when its fine detail is zero.  [`disqualify_on_coarse_zero`]
//! rejects the one combination that is never acceptable: a candidate whose coarse
//! projection vanished while its detail did not ([`super::CoarseningVerdict`]'s
//! `CoarseZeroWithDetail`).  [`adversarial_cases`] pins the four shapes that must
//! always refuse.

use super::{
    coarsen, decoded_madd_relations, discover_madd_correction, measure_madd_levels, solve_complete,
    Base, BasePoly, CoarseningContext, CoarseningMeasurement, CoarseningPlan, CoarseningStep,
    ExactResidual, Fingerprint, FingerprintClass, InitialisationObligation, LinearEquation,
    MaddRelations, Monomial, Observation, OutcomeStats, OuterComposition, ProgramPointId, Quantity,
    SearchBudget, SemanticContextId, SemanticTransition, SignatureBank, SolveStatus,
    StateVersionId, Summation,
};

// ---------------------------------------------------------------------------
// A. The five configurations (T11.41.9)
// ---------------------------------------------------------------------------

/// The five pre-registered configurations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Configuration {
    /// Flat algebraic solver: solve the uncoarsened residual directly.
    AFlat,
    /// Coarsening plus static inference: solve the coarse residual against a
    /// supplied coarse generator, with no residual-monomial rule.
    BCoarsenStatic,
    /// Coarsening plus inverse telescoping: the XCII.179 discovery path.
    CCoarsenInverse,
    /// Coarsening plus residual-directed signature matching: the XCII.193 bank.
    DCoarsenSignature,
    /// Full multiresolution with aligned drift and slew.
    EMultiresolution,
}

impl Configuration {
    /// Every configuration, in pre-registered order.
    pub const ALL: [Configuration; 5] = [
        Configuration::AFlat,
        Configuration::BCoarsenStatic,
        Configuration::CCoarsenInverse,
        Configuration::DCoarsenSignature,
        Configuration::EMultiresolution,
    ];

    /// Every configuration, in pre-registered order.
    pub fn all() -> &'static [Configuration] {
        &Self::ALL
    }
}

/// What a configuration produced.
///
/// This type deliberately has no `accepted`, `closed` or `proved` variant: a
/// configuration proposes or obstructs, and the kernel decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigurationOutcome {
    /// A proposal.  Never a proof: it names what to try next.
    Candidate {
        /// A human-readable account of the proposed correction.
        description: String,
    },
    /// The configuration could not cover the residual's directions.
    Obstruction {
        /// The residual monomials the configuration did not account for.
        directions: Vec<String>,
    },
    /// The configuration could not be constructed on this input.
    Unsupported(String),
    /// The configuration was not run, with the exact reason.
    NotRun(String),
}

/// One configuration's measured result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigurationResult {
    /// Which configuration this is.
    pub configuration: Configuration,
    /// What it produced.
    pub outcome: ConfigurationOutcome,
    /// The frozen `max_steps` budget.
    pub budget: usize,
    /// The distinct factor quantities in the residual the arm works on.
    pub atoms: usize,
    /// The generator monomials (`W*q`, `q` unprimed) the residual supports.
    pub providers: usize,
    /// The residual monomials at the arm's resolution.
    pub monomials: usize,
    /// Target-specific facts the harness supplied rather than derived.
    pub human_interventions: usize,
    /// Peak memory for this arm, when it is separately measurable.
    ///
    /// Always `None` here: the arms share one process, so a per-arm high-water
    /// mark is not attributable.  Recorded rather than invented.
    pub peak_memory_kb: Option<u64>,
    /// The coarse residual the configuration acted on.
    ///
    /// This field is part of the disqualification contract: a candidate is
    /// disqualified when this is zero while [`Self::detail`] is non-zero.  It is
    /// not in the minimal metric set, but
    /// [`disqualify_on_coarse_zero`] cannot examine what is not stored.
    pub coarse: ExactResidual,
    /// The fine leftover the coarsening dropped, exactly.
    pub detail: ExactResidual,
}

impl ConfigurationResult {
    /// Whether this result reports a candidate.
    pub fn is_candidate(&self) -> bool {
        matches!(self.outcome, ConfigurationOutcome::Candidate { .. })
    }

    /// Whether the result reports the dangerous coarse-zero-with-detail shape.
    pub fn is_coarse_zero_with_detail(&self) -> bool {
        self.coarse.is_zero() && !self.detail.is_zero()
    }
}

/// Reject any configuration that reports a candidate while its coarse residual
/// vanished and its detail survived.
///
/// This is the only disqualification rule the experiment applies.  A coarse zero
/// with a non-zero detail is exactly the `(q, -q)` / `C = [1 1]` cancellation:
/// the projection dropped the residual, so a "candidate" built on it is empty.
pub fn disqualify_on_coarse_zero(results: &[ConfigurationResult]) -> Result<(), String> {
    for result in results {
        if result.is_candidate() && result.is_coarse_zero_with_detail() {
            return Err(format!(
                "configuration {:?} reports a candidate with a coarse-zero residual and a \
                 non-zero detail; the coarse projection dropped the residual",
                result.configuration
            ));
        }
    }
    Ok(())
}

/// Run the five configurations on the real decoded `madd` chain at one budget.
///
/// The result is returned in pre-registered order `A, B, C, D, E`.  A
/// configuration that cannot be constructed on this input is `Unsupported`; one
/// that is deliberately not run is `NotRun` with its reason.  No arm claims
/// acceptance.
pub fn run_madd_experiment(
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
) -> Vec<ConfigurationResult> {
    let Some(relations) = decoded_madd_relations(outer, inner) else {
        return not_run_all(
            budget,
            "decoded_madd_relations returned None: the decoded chain does not determine the madd relations",
        );
    };

    let measurements = match measure_madd_levels(&relations) {
        Ok(measurements) => measurements,
        Err(reason) => return not_run_all(budget, &reason),
    };
    let (Some(flat_measurement), Some(grouped_measurement)) = (
        measurement_at(&measurements, CoarseningStep::Flat),
        measurement_at(&measurements, CoarseningStep::GroupCarriers),
    ) else {
        return not_run_all(
            budget,
            "the madd levels did not report Flat and GroupCarriers",
        );
    };

    // Rebuild the exact residuals the measurements were taken on.  This mirrors
    // `destination.rs`'s `flat_frame_residual` / `madd_residuals`; the counts are
    // cross-checked below so the two constructions cannot silently diverge.
    let (flat, grouped, detail) = match madd_residuals(&relations) {
        Ok(residuals) => residuals,
        Err(reason) => return not_run_all(budget, &reason),
    };
    if flat.terms().len() != flat_measurement.monomials
        || grouped.terms().len() != grouped_measurement.monomials
    {
        return not_run_all(
            budget,
            "the rebuilt residuals disagree with measure_madd_levels; refusing to report a mixed construction",
        );
    }

    // C is the reference discovery: B and D are compared against it.
    let discovery = discover_madd_correction(outer, inner, budget);

    vec![
        flat_arm(budget, flat_measurement, &flat),
        static_arm(budget, grouped_measurement, &grouped),
        inverse_arm(
            budget,
            grouped_measurement,
            &grouped,
            &detail,
            discovery.as_ref(),
        ),
        signature_arm(
            budget,
            grouped_measurement,
            &grouped,
            &detail,
            discovery.as_ref(),
        ),
        multiresolution_arm(budget),
    ]
}

fn measurement_at(
    measurements: &[CoarseningMeasurement],
    level: CoarseningStep,
) -> Option<CoarseningMeasurement> {
    measurements
        .iter()
        .find(|measurement| measurement.level == level)
        .copied()
}

fn not_run_all(budget: &SearchBudget, reason: &str) -> Vec<ConfigurationResult> {
    Configuration::ALL
        .iter()
        .map(|configuration| ConfigurationResult {
            configuration: *configuration,
            outcome: ConfigurationOutcome::NotRun(reason.to_string()),
            budget: budget.max_steps,
            atoms: 0,
            providers: 0,
            monomials: 0,
            human_interventions: 0,
            peak_memory_kb: None,
            coarse: ExactResidual::new(LinearEquation::zero()),
            detail: ExactResidual::new(LinearEquation::zero()),
        })
        .collect()
}

fn result(
    configuration: Configuration,
    outcome: ConfigurationOutcome,
    budget: &SearchBudget,
    measurement: CoarseningMeasurement,
    coarse: &LinearEquation,
    detail: &LinearEquation,
    human_interventions: usize,
) -> ConfigurationResult {
    ConfigurationResult {
        configuration,
        outcome,
        budget: budget.max_steps,
        atoms: measurement.atoms,
        providers: measurement.providers,
        monomials: measurement.monomials,
        human_interventions,
        peak_memory_kb: None,
        coarse: ExactResidual::new(coarse.clone()),
        detail: ExactResidual::new(detail.clone()),
    }
}

// ---------------------------------------------------------------------------
// A — flat algebraic solver (no coarsening)
// ---------------------------------------------------------------------------

/// A runs the exact solver on the flat residual with no columns: no coarsening
/// supplies a coarse generator, and no residual-monomial rule is active.  The
/// residual's directions are therefore uncovered, and A obstructs.
///
/// [`solve_complete`] is invoked for real; its `ProvenInconsistent` /
/// `SearchExhausted` statuses map to [`ConfigurationOutcome::Obstruction`], the
/// same convention `ExactInverseTelescoper` uses.  A `Solved` (impossible with
/// zero columns and a non-zero target) would be reported as a candidate.
fn flat_arm(
    budget: &SearchBudget,
    measurement: CoarseningMeasurement,
    flat: &LinearEquation,
) -> ConfigurationResult {
    let report = solve_complete(flat, &[], budget);
    let outcome = match report.status {
        SolveStatus::Solved => ConfigurationOutcome::Candidate {
            description: "the flat solver returned an exact solution with no columns; recorded \
                          as a candidate, not a proof"
                .to_string(),
        },
        _ => ConfigurationOutcome::Obstruction {
            directions: directions(flat),
        },
    };
    result(
        Configuration::AFlat,
        outcome,
        budget,
        measurement,
        flat,
        &LinearEquation::zero(),
        0,
    )
}

// ---------------------------------------------------------------------------
// B — coarsening + static inference (supplied coarse generator)
// ---------------------------------------------------------------------------

/// B coarsens exactly as C does, then solves the coarse residual against a
/// *supplied* coarse generator instead of discovering the generator from the
/// residual's support.
///
/// The generator is `W*C`, the coarse weighted carried entry.  Supplying it is
/// the one human intervention B needs; D supplies one too (the seeded
/// fingerprint).  The column is the exact difference `D_T(W*C) = B*W*C' - W*C`
/// after the ghost step `W' = B*W`.  On `madd` the coarse residual is
/// `W*C - B*W*C'`, so the solver returns `λ = -1` and the potential is `-W*C`.
fn static_arm(
    budget: &SearchBudget,
    measurement: CoarseningMeasurement,
    grouped: &LinearEquation,
) -> ConfigurationResult {
    let w = Quantity::value("W");
    let c = Quantity::value("C");
    let generator = Monomial::product(&w, &c);

    // The coarse transition versions the carried atom: C -> C', W -> W' = B*W.
    let w_next = Quantity::value("W'");
    let c_next = Quantity::value("C'");
    let mut defect = LinearEquation::zero();
    defect.add_monomial(Monomial::product(&w_next, &c_next), BasePoly::constant(1));
    defect.add_monomial(generator.clone(), BasePoly::constant(-1));
    // Substitute the ghost step W' := B*W (an exact expression for W').
    let mut ghost_value = LinearEquation::zero();
    ghost_value.add_term(w.clone(), BasePoly::base_pow(1));
    let column = defect.substitute(&w_next, &ghost_value);

    let report = solve_complete(grouped, std::slice::from_ref(&column), budget);
    let outcome = match report.status {
        SolveStatus::Solved => {
            let coefficient = report
                .coefficients
                .first()
                .cloned()
                .unwrap_or_else(BasePoly::zero);
            let potential = single(&generator).scale(&coefficient);
            ConfigurationOutcome::Candidate {
                description: format!(
                    "supplied coarse generator `{}`; solver coefficient {}; potential `{}`; \
                     no residual-monomial rule (one supplied fact)",
                    generator.render(),
                    coefficient.render(Base::Symbol),
                    render(&potential)
                ),
            }
        }
        status => {
            let mut uncovered = directions(grouped);
            uncovered.push(format!("(solver status: {status:?})"));
            ConfigurationOutcome::Obstruction {
                directions: uncovered,
            }
        }
    };
    result(
        Configuration::BCoarsenStatic,
        outcome,
        budget,
        measurement,
        grouped,
        &LinearEquation::zero(),
        1,
    )
}

// ---------------------------------------------------------------------------
// C — coarsening + inverse telescoping (XCII.179)
// ---------------------------------------------------------------------------

/// C is the XCII.179 residual-monomial path, run on the real frame system.  The
/// result is the reference discovery B and D are compared against.
fn inverse_arm(
    budget: &SearchBudget,
    measurement: CoarseningMeasurement,
    grouped: &LinearEquation,
    detail: &LinearEquation,
    discovery: Option<&super::FrameDiscoveryResult>,
) -> ConfigurationResult {
    let outcome = match discovery {
        Some(discovery) => {
            let generators = discovery
                .generators
                .iter()
                .map(Monomial::render)
                .collect::<Vec<_>>()
                .join(", ");
            let chosen = chosen_refinement(discovery);
            match &discovery.outcome {
                super::DiscoveryOutcome::Candidate { .. } => ConfigurationOutcome::Candidate {
                    description: format!(
                        "residual-monomial discovery: generators [{generators}], potential terms [{}]",
                        chosen.join(", ")
                    ),
                },
                super::DiscoveryOutcome::Obstruction { residual, .. } => {
                    ConfigurationOutcome::Obstruction {
                        directions: directions(residual.relation()),
                    }
                }
                super::DiscoveryOutcome::Unsupported => ConfigurationOutcome::Unsupported(
                    discovery
                        .reason
                        .clone()
                        .unwrap_or_else(|| "the frame discovery was unsupported".to_string()),
                ),
                super::DiscoveryOutcome::BudgetExhausted => ConfigurationOutcome::NotRun(format!(
                    "the frame discovery exhausted the frozen budget of {} steps",
                    budget.max_steps
                )),
            }
        }
        None => ConfigurationOutcome::Unsupported(
            "madd_frame returned None: the decoded chain has no symbolic weighted direction"
                .to_string(),
        ),
    };
    result(
        Configuration::CCoarsenInverse,
        outcome,
        budget,
        measurement,
        grouped,
        detail,
        0,
    )
}

// ---------------------------------------------------------------------------
// D — coarsening + residual-directed signature matching (XCII.193 bank)
// ---------------------------------------------------------------------------

const MADD_DOMAIN: &str = "weighted-boundary/carry-pair";

/// D seeds the XCII.193 bank with the `madd` coarse shape and the refinement C
/// discovered, then retrieves from the **real** coarse observation.  The
/// retrieval is a candidate generator: it must return the stored refinement, and
/// the equality is recorded rather than assumed.
///
/// The bank is seeded with the answer, so this is a *retrieval-fidelity* check,
/// not independent discovery.  That is exactly what the pre-registration states.
fn signature_arm(
    budget: &SearchBudget,
    measurement: CoarseningMeasurement,
    grouped: &LinearEquation,
    detail: &LinearEquation,
    discovery: Option<&super::FrameDiscoveryResult>,
) -> ConfigurationResult {
    let Some(discovery) = discovery else {
        return result(
            Configuration::DCoarsenSignature,
            ConfigurationOutcome::Unsupported(
                "no reference discovery to seed the bank with; madd_frame returned None"
                    .to_string(),
            ),
            budget,
            measurement,
            grouped,
            detail,
            0,
        );
    };
    let stored = chosen_refinement(discovery);

    let context = semantic_context();
    let observation = Observation {
        level: CoarseningStep::GroupCarriers,
        coarse: ExactResidual::new(grouped.clone()),
        detail: ExactResidual::new(detail.clone()),
        domain: MADD_DOMAIN.to_string(),
        context: context.clone(),
    };
    let shape = observation.shape();

    let mut bank = SignatureBank::new();
    bank.insert(Fingerprint {
        class: FingerprintClass::UnmatchedWeightedBoundary,
        level: CoarseningStep::GroupCarriers,
        shape: shape.clone(),
        domain: MADD_DOMAIN.to_string(),
        state_correspondence: "pre@k -> post@k+1".to_string(),
        dependency_topology: vec!["weighted-boundary".to_string(), "carry-pair".to_string()],
        candidate_refinement: stored.clone(),
        historical_outcome: OutcomeStats::default(),
    });

    let retrievals = bank.retrieve(&observation);
    let outcome = match retrievals.as_slice() {
        [] => ConfigurationOutcome::Unsupported(format!(
            "the seeded fingerprint did not retrieve for the coarse shape `{shape}`"
        )),
        [retrieval, ..] => {
            let retrieved = retrieval.candidate_refinement.clone();
            let matches = retrieved == stored;
            let description = if matches {
                format!(
                    "retrieved {:?} at {:?} (exact shape match: {}); the retrieved refinement \
                     equals C's discovered refinement [{}]",
                    retrieval.class,
                    retrieval.level,
                    retrieval.exact_shape_match,
                    retrieved.join(", ")
                )
            } else {
                format!(
                    "retrieved refinement [{}] differs from C's discovered refinement [{}]; \
                     the difference is recorded, not hidden",
                    retrieved.join(", "),
                    stored.join(", ")
                )
            };
            ConfigurationOutcome::Candidate { description }
        }
    };
    result(
        Configuration::DCoarsenSignature,
        outcome,
        budget,
        measurement,
        grouped,
        detail,
        1,
    )
}

// ---------------------------------------------------------------------------
// E — full multiresolution
// ---------------------------------------------------------------------------

/// E is `NotRun`.  The single decoded `madd` frame yields exactly one
/// observation per resolution, and [`super::trajectory`] refuses a mixed-level
/// slice (`IncomparableResolutions`).  Producing drift and slew needs at least
/// two aligned observations at one resolution; none is derivable from the one
/// frame, and fabricating a time series is forbidden.  This mirrors the XCII.193
/// transport finding: the multiscale layer has no real trajectory to classify.
fn multiresolution_arm(budget: &SearchBudget) -> ConfigurationResult {
    ConfigurationResult {
        configuration: Configuration::EMultiresolution,
        outcome: ConfigurationOutcome::NotRun(
            "the madd frame yields one observation per resolution (Flat, GroupCarriers); \
             `trajectory` refuses a mixed-resolution slice, and no second aligned observation at \
             a single resolution is derivable from the single decoded frame. Producing drift/slew \
             would require fabricating a trajectory, so E is not run"
                .to_string(),
        ),
        budget: budget.max_steps,
        atoms: 0,
        providers: 0,
        monomials: 0,
        human_interventions: 0,
        peak_memory_kb: None,
        coarse: ExactResidual::new(LinearEquation::zero()),
        detail: ExactResidual::new(LinearEquation::zero()),
    }
}

// ---------------------------------------------------------------------------
// B. The adversarial suite (T11.41.5.3)
// ---------------------------------------------------------------------------

/// One adversarial residual shape: a coarse projection and the fine leftover it
/// leaves behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdversarialCase {
    /// A short human-readable name for the mechanism.
    pub name: String,
    /// The coarse residual.
    pub coarse: ExactResidual,
    /// The fine detail the coarsening dropped.
    pub detail: ExactResidual,
}

/// The four adversarial cases that must always be refused.
///
/// Each is the dangerous shape of [`ConfigurationResult::is_coarse_zero_with_detail`]:
/// the coarse projection is zero while the detail survives.  In every case the
/// detail is non-zero, so [`must_refuse`] is `true`.
pub fn adversarial_cases() -> Vec<AdversarialCase> {
    vec![
        // (q, -q) cancellation: the two coarse terms annihilate, leaving the
        // fine witness behind.
        case(
            "the (q, -q) cancellation",
            cancelled("q"),
            nonzero(&[("witness", 1)]),
        ),
        // A two-word carry whose two per-word errors cancel in the coarse sum.
        case(
            "two-word carry whose errors cancel in the coarse sum",
            cancelled_pair("carry_lo", "carry_hi"),
            nonzero(&[("carry_error", 1)]),
        ),
        // A memory partition whose affected and unaffected terms cancel.
        case(
            "memory partition whose affected and unaffected terms cancel",
            cancelled_pair("affected_limb", "unaffected_region"),
            nonzero(&[("partition_error", 1)]),
        ),
        // A discrepancy visible only at loop exit: the loop body's coarse signal
        // closes, but the exit leaves a residual.
        case(
            "loop-exit-only discrepancy",
            ExactResidual::new(LinearEquation::zero()),
            nonzero(&[("exit_error", 1)]),
        ),
    ]
}

/// A case must be refused when its detail is non-zero.
pub fn must_refuse(case: &AdversarialCase) -> bool {
    !case.detail.is_zero()
}

fn case(name: &str, coarse: ExactResidual, detail: ExactResidual) -> AdversarialCase {
    AdversarialCase {
        name: name.to_string(),
        coarse,
        detail,
    }
}

/// A coarse residual equal to `q - q`, which the exact algebra reduces to zero.
fn cancelled(name: &str) -> ExactResidual {
    let mut relation = LinearEquation::zero();
    relation.add_term(Quantity::value(name), BasePoly::constant(1));
    relation.add_term(Quantity::value(name), BasePoly::constant(-1));
    ExactResidual::new(relation)
}

/// A coarse residual equal to `a - a + b - b`, again exactly zero.
fn cancelled_pair(left: &str, right: &str) -> ExactResidual {
    let mut relation = LinearEquation::zero();
    relation.add_term(Quantity::value(left), BasePoly::constant(1));
    relation.add_term(Quantity::value(left), BasePoly::constant(-1));
    relation.add_term(Quantity::value(right), BasePoly::constant(1));
    relation.add_term(Quantity::value(right), BasePoly::constant(-1));
    ExactResidual::new(relation)
}

fn nonzero(terms: &[(&str, i64)]) -> ExactResidual {
    let mut relation = LinearEquation::zero();
    for (name, coefficient) in terms {
        relation.add_term(Quantity::value(*name), BasePoly::constant(*coefficient));
    }
    ExactResidual::new(relation)
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// The exact flat (`W*X6 + B*W*X7 - B*W*X6' - B^2*W*X7'`), grouped
/// (`W*C - B*W*C'`), and detail residuals of the decoded `madd` frame.
///
/// This mirrors `destination.rs`'s private `flat_frame_residual` and
/// `madd_residuals` so the harness can carry the residuals (the measurement
/// accessor only returns counts).  `run_madd_experiment` cross-checks the
/// monomial counts against [`measure_madd_levels`] and refuses a disagreement.
fn madd_residuals(
    relations: &MaddRelations,
) -> Result<(LinearEquation, LinearEquation, LinearEquation), String> {
    if relations.carry_pair.len() != 2 {
        return Err(format!(
            "the madd residual needs a two-word carry pair, found {}",
            relations.carry_pair.len()
        ));
    }
    let w = Quantity::value("W");
    let lo = Quantity::value(relations.carry_pair[0].clone());
    let hi = Quantity::value(relations.carry_pair[1].clone());
    let lo_next = Quantity::value(format!("{}'", relations.carry_pair[0]));
    let hi_next = Quantity::value(format!("{}'", relations.carry_pair[1]));

    let mut flat = LinearEquation::zero();
    flat.add_monomial(Monomial::product(&w, &lo), BasePoly::constant(1));
    flat.add_monomial(Monomial::product(&w, &hi), BasePoly::base_pow(1));
    flat.add_monomial(Monomial::product(&w, &lo_next), BasePoly::base_pow(1).neg());
    flat.add_monomial(Monomial::product(&w, &hi_next), BasePoly::base_pow(2).neg());

    let mut relation = LinearEquation::zero();
    relation.add_term(lo.clone(), BasePoly::constant(1));
    relation.add_term(hi.clone(), BasePoly::constant(1));
    let transition = SemanticTransition::new(relation, vec![lo, hi])
        .map_err(|refusal| format!("cannot build the carry transition: {refusal:?}"))?;
    let context = CoarseningContext::new(semantic_context()).with_transition(transition);
    let plan = CoarseningPlan::through(CoarseningStep::GroupCarriers);
    let grouped = coarsen(&flat, &plan, &context).map_err(|refusal| refusal.to_string())?;
    grouped
        .check()
        .map_err(|reason| format!("the carrier grouping does not replay: {reason}"))?;

    Ok((flat, grouped.coarse, grouped.detail))
}

fn semantic_context() -> SemanticContextId {
    let init = InitialisationObligation::new(ProgramPointId::preamble(), StateVersionId::initial());
    SemanticContextId::of_initialisation(&init)
}

/// The refinement C discovered, rendered as the bank stores it.
fn chosen_refinement(discovery: &super::FrameDiscoveryResult) -> Vec<String> {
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

fn single(monomial: &Monomial) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_monomial(monomial.clone(), BasePoly::constant(1));
    relation
}

fn directions(relation: &LinearEquation) -> Vec<String> {
    relation
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.render())
        .collect()
}

/// Render a relation over its monomials, for receipts and descriptions.
fn render(relation: &LinearEquation) -> String {
    let parts: Vec<String> = relation
        .terms()
        .iter()
        .map(|(monomial, coefficient)| {
            format!("{}*{}", coefficient.render(Base::Symbol), monomial.render())
        })
        .collect();
    parts.join(" + ")
}

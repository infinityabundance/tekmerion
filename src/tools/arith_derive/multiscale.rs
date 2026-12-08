//! Multiscale residuals: drift and slew over exact observations (XCII.193).
//!
//! A [`LevelObservation`] carries two exact signals: the `coarse` residual that
//! the current abstraction retains and the `detail` residual it leaves behind.
//! [`decompose`] wraps both without dropping either.  A sequence of same-level
//! observations yields exact first differences:
//!
//!  * `drift_t = coarse_t - coarse_{t-1}` -- how the retained structure moves;
//!  * `slew_t  = detail_t - detail_{t-1}` -- how the unexplained leftover moves.
//!
//! Both are computed with the project's exact integer algebra over
//! [`LinearEquation`]; there is no floating point and no rounding.
//!
//! # Transfer between resolutions
//!
//! [`transport`] admits only the identity case: moving an observation to the
//! resolution it already has.  [`transport_with`] performs a genuine level change
//! by delegating to the exact coarsening operator in [`coarsen`]: transporting the
//! coarse component `r` to `target` is exactly `coarsen(r, plan, context)`, and
//! the resulting observation's `coarse`/`detail` are that coarsening's exact
//! components at `target`.  A target finer than the observation's level is
//! refused as [`TransportRefusal::IncomparableResolutions`] -- this layer never
//! invents a refinement -- and a coarsening the operator refuses is surfaced as
//! [`TransportRefusal::CoarseningFailed`] rather than silently reinterpreted.
//! [`trajectory`] still requires one resolution, so a caller mixing levels must
//! transport explicitly with [`transport_with`] before asking for drift and slew.
//!
//! # Progress is an inference
//!
//! [`classify_progress`] is an *inference*, documented as such.  It is not a
//! theorem and it does not discharge anything.  It observes whether the drift
//! magnitude shrank at the finest and at the coarsest resolution present.

use super::coarsen::{coarsen, CoarseningContext, CoarseningPlan, CoarseningStep};
use super::exact_int::ExactInt;
use super::expr::{BasePoly, LinearEquation};
use super::inverse::ExactResidual;

/// One exact observation at one resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelObservation {
    /// The resolution the observation was taken at.
    pub level: CoarseningStep,
    /// The retained coarse signal.
    pub coarse: ExactResidual,
    /// The fine leftover.
    pub detail: ExactResidual,
}

/// A decomposed observation that keeps both signals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiscaleResidual {
    /// The resolution the observation was taken at.
    pub level: CoarseningStep,
    /// The retained coarse signal.
    pub coarse: ExactResidual,
    /// The fine leftover.
    pub detail: ExactResidual,
}

/// Carry both signals of `observation` without loss.
pub fn decompose(observation: &LevelObservation) -> MultiscaleResidual {
    MultiscaleResidual {
        level: observation.level,
        coarse: observation.coarse.clone(),
        detail: observation.detail.clone(),
    }
}

/// Why a transport was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportRefusal {
    /// The two observations live at incomparable resolutions.  The identity is
    /// always admitted; a target finer than the observation's level is refused
    /// because this layer does not invent a refinement.
    IncomparableResolutions {
        /// The observation's resolution.
        from: CoarseningStep,
        /// The requested resolution.
        to: CoarseningStep,
    },
    /// A level change required a coarsening the operator refused.  The string is
    /// the [`super::coarsen::CoarseningRefusal`]'s reason, so the transport never
    /// passes silently when the coarse form cannot be built.
    CoarseningFailed(String),
}

/// Transport `obs` to `target`.
///
/// The only admitted case is `target == obs.level` (the identity).  Any other
/// target is refused: without the coarsening operator and its definitions, the
/// residuals would be reinterpreted in a basis they were not computed in.  Use
/// [`transport_with`] when an explicit coarsening operator is available.
pub fn transport(
    obs: &LevelObservation,
    target: CoarseningStep,
) -> Result<LevelObservation, TransportRefusal> {
    if target == obs.level {
        Ok(obs.clone())
    } else {
        Err(TransportRefusal::IncomparableResolutions {
            from: obs.level,
            to: target,
        })
    }
}

/// Transport an observation to `target` using an explicit coarsening operator.
///
/// Transporting the coarse component `r = observation.coarse` from its current
/// level to `target` is exactly `coarsen(r, plan, context)`.  The returned
/// observation has `coarse = result.coarse`, `detail = result.detail`, and
/// `level = target`; by [`super::coarsen::CoarseningResult::check`], lifting the
/// new coarse and adding the new detail reproduces `r` exactly.
///
/// A `target` finer than the observation's level is refused as
/// [`TransportRefusal::IncomparableResolutions`]: this API does not invent a
/// refinement.  A coarsening the operator refuses is surfaced as
/// [`TransportRefusal::CoarseningFailed`] carrying the operator's reason, never
/// as a silent pass.
pub fn transport_with(
    observation: &LevelObservation,
    target: CoarseningStep,
    plan: &CoarseningPlan,
    context: &CoarseningContext,
) -> Result<LevelObservation, TransportRefusal> {
    if target.rank() < observation.level.rank() {
        return Err(TransportRefusal::IncomparableResolutions {
            from: observation.level,
            to: target,
        });
    }
    let result = coarsen(observation.coarse.relation(), plan, context)
        .map_err(|refusal| TransportRefusal::CoarseningFailed(refusal.to_string()))?;
    // The decomposition must replay exactly; refuse rather than carry a
    // transport that would not reconstruct the original coarse component.
    result.check().map_err(TransportRefusal::CoarseningFailed)?;
    Ok(LevelObservation {
        level: target,
        coarse: ExactResidual::new(result.coarse),
        detail: ExactResidual::new(result.detail),
    })
}

/// The exact drift and slew of one observation against its predecessor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftSlew {
    /// The resolution of the observation.
    pub level: CoarseningStep,
    /// `coarse_t - coarse_{t-1}` (with `coarse_{-1} = 0`).
    pub drift: ExactResidual,
    /// `detail_t - detail_{t-1}` (with `detail_{-1} = 0`).
    pub slew: ExactResidual,
}

/// Compute the exact drift and slew of `observations`.
///
/// All observations must share one resolution.  A mixed-level slice is refused
/// with [`TransportRefusal::IncomparableResolutions`]; the caller must transport
/// the observations to a common resolution explicitly -- with [`transport`] for
/// the identity case or [`transport_with`] for a genuine level change -- before
/// asking for drift and slew.  An empty slice yields an empty trajectory.
pub fn trajectory(observations: &[LevelObservation]) -> Result<Vec<DriftSlew>, TransportRefusal> {
    let Some(first) = observations.first() else {
        return Ok(Vec::new());
    };
    for observation in observations {
        if observation.level != first.level {
            return Err(TransportRefusal::IncomparableResolutions {
                from: first.level,
                to: observation.level,
            });
        }
    }

    let mut out = Vec::with_capacity(observations.len());
    let mut previous_coarse = zero_residual();
    let mut previous_detail = zero_residual();
    for observation in observations {
        let drift = subtract(&observation.coarse, &previous_coarse);
        let slew = subtract(&observation.detail, &previous_detail);
        out.push(DriftSlew {
            level: observation.level,
            drift,
            slew,
        });
        previous_coarse = observation.coarse.clone();
        previous_detail = observation.detail.clone();
    }
    Ok(out)
}

/// Whether progress is visible locally, globally, or both.
///
/// This is an **inference** about the observed drift magnitudes, not a theorem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// The finest resolution present shows a strict drift reduction.
    pub local: bool,
    /// The coarsest resolution present shows a strict drift reduction.
    pub global: bool,
}

/// Classify progress from a trajectory of drift/slew observations.
///
/// The finest resolution decides `local`; the coarsest decides `global`.  A
/// coarsest drift that is flat (its magnitude does not shrink) yields
/// `global == false` even when a finer signal improves -- the case the design
/// asks to distinguish.  The classification is an inference, not a proof.
pub fn classify_progress(trajectory: &[DriftSlew]) -> Progress {
    Progress {
        local: level_improves(trajectory, true),
        global: level_improves(trajectory, false),
    }
}

/// Whether the drift magnitude strictly shrinks at the finest (`true`) or
/// coarsest (`false`) resolution present.
fn level_improves(trajectory: &[DriftSlew], finest: bool) -> bool {
    let Some(target_rank) =
        trajectory
            .iter()
            .map(|entry| entry.level.rank())
            .reduce(|left, right| {
                if finest {
                    left.min(right)
                } else {
                    left.max(right)
                }
            })
    else {
        return false;
    };
    let magnitudes: Vec<ExactInt> = trajectory
        .iter()
        .filter(|entry| entry.level.rank() == target_rank)
        .map(|entry| magnitude(&entry.drift))
        .collect();
    match (magnitudes.first(), magnitudes.last()) {
        (Some(first), Some(last)) if magnitudes.len() >= 2 => last < first,
        _ => false,
    }
}

/// A non-negative exact size of a residual: the sum of the absolute coefficients
/// over every term.  It is a comparison aid for the progress inference, not a
/// norm with any algebraic claim.
fn magnitude(residual: &ExactResidual) -> ExactInt {
    let mut total = ExactInt::zero();
    for (_, coefficient) in residual.relation().terms() {
        for value in coefficient.all_coefficients() {
            total = total.add(&value.abs());
        }
    }
    total
}

/// The exact difference `left - right`, computed over `LinearEquation`.
fn subtract(left: &ExactResidual, right: &ExactResidual) -> ExactResidual {
    let minus_one = BasePoly::constant(-1);
    ExactResidual::new(left.relation().add(&right.relation().scale(&minus_one)))
}

fn zero_residual() -> ExactResidual {
    ExactResidual::new(LinearEquation::zero())
}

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
//! A trajectory requires one resolution.  [`transport`] admits only the identity
//! case in this module: moving an observation to the resolution it already has.
//! Any genuine change of resolution needs an explicit coarsening operator with
//! its own definition and refinement context, which is not part of this module;
//! [`transport`] therefore refuses it as [`TransportRefusal::IncomparableResolutions`]
//! rather than silently reinterpreting residuals in a foreign basis.  Real
//! coarsening is supplied by `coarsen.rs`; this layer does not guess.
//!
//! # Progress is an inference
//!
//! [`classify_progress`] is an *inference*, documented as such.  It is not a
//! theorem and it does not discharge anything.  It observes whether the drift
//! magnitude shrank at the finest and at the coarsest resolution present.

use super::coarsen::CoarseningStep;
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportRefusal {
    /// The two observations live at incomparable resolutions.  In this module
    /// the only admitted transport is the identity; a genuine change of level
    /// would need an explicit coarsening operator.
    IncomparableResolutions {
        /// The observation's resolution.
        from: CoarseningStep,
        /// The requested resolution.
        to: CoarseningStep,
    },
}

/// Transport `obs` to `target`.
///
/// The only admitted case is `target == obs.level` (the identity).  Any other
/// target is refused: without the coarsening operator and its definitions, the
/// residuals would be reinterpreted in a basis they were not computed in.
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
/// with [`TransportRefusal::IncomparableResolutions`]; it must be transported to
/// a common resolution first (possible here only when the observations already
/// share it).  An empty slice yields an empty trajectory.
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
        for value in coefficient.coeffs() {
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

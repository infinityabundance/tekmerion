//! Bounded residual feedback loop (DSFB's closed loop, TODO T6.5.4 / defect B).
//!
//! Discovery alone is open-loop: it prints a candidate and stops.  This module
//! closes the loop:
//!
//! 1. **attempt** the proof with the current candidate;
//! 2. on failure, **capture** the exact residual goal + hypotheses the kernel
//!    left (`Prover::attempt` returns them verbatim);
//! 3. **feed** the residual to discovery, which proposes a refinement;
//! 4. **retry** with the refined candidate.
//!
//! The loop is bounded (`max_iterations`, normally 3).  Every attempt is
//! recorded in a [`Trajectory`] with the iteration number, the verbatim
//! residual, the candidate and the outcome.  The final candidate is marked
//! `residual_driven` only when a *captured residual* produced it — a candidate
//! that closes on the first attempt is not residual-driven.
//!
//! The loop is tooling: it never decides that a proof is closed.  `Prover` is
//! the caller's interface to the real HOL run; the trajectory is a record, not
//! a claim.

use crate::tools::residual::SparseSum;
use std::collections::{BTreeMap, BTreeSet};

/// The domain a residual measure lives in.  Two measures are comparable only
/// when their domains are identical: the same originating obligation, the same
/// atom basis and the same positional weights.  Subtraction across different
/// domains is refused (T7.4.1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ResidualDomain {
    /// The originating obligation identity.
    pub obligation: String,
    /// The atom basis, sorted.
    pub atoms: BTreeSet<String>,
    /// The positional weights present, sorted.
    pub weights: BTreeSet<usize>,
}

/// A scalar read-out of one residual on a fixed domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidualMeasure {
    /// The domain.
    pub domain: ResidualDomain,
    /// The normalised terms `(atom, weight, coefficient)`.
    pub terms: Vec<(String, usize, i64)>,
}

impl ResidualMeasure {
    /// Build a measure on an explicit, fixed domain.  The basis is the atom
    /// universe of the obligation, not the atoms that happen to be non-zero at
    /// this attempt; that is what makes successive measures comparable.
    pub fn with_basis(
        obligation: &str,
        atoms: &[&str],
        weights: &[usize],
        terms: &[(&str, usize, i64)],
    ) -> ResidualMeasure {
        ResidualMeasure {
            domain: ResidualDomain {
                obligation: obligation.to_string(),
                atoms: atoms.iter().map(|a| (*a).to_string()).collect(),
                weights: weights.iter().copied().collect(),
            },
            terms: terms
                .iter()
                .map(|(a, w, c)| ((*a).to_string(), *w, *c))
                .collect(),
        }
    }

    /// Build a measure from a sparse sum, deriving the domain from the sum.
    /// Successive measures built this way are comparable only when every sum
    /// has the same non-zero atoms; callers that track a fixed obligation
    /// should use [`ResidualMeasure::with_basis`].
    pub fn from_sparse(obligation: &str, sum: &SparseSum) -> ResidualMeasure {
        let atoms = sum.terms.iter().map(|t| t.atom.clone()).collect();
        let weights = sum.terms.iter().map(|t| t.weight).collect();
        ResidualMeasure {
            domain: ResidualDomain {
                obligation: obligation.to_string(),
                atoms,
                weights,
            },
            terms: sum
                .terms
                .iter()
                .map(|t| (t.atom.clone(), t.weight, t.coeff))
                .collect(),
        }
    }

    /// `NF(L - R)`: the L1 norm of the normalised sparse difference.  This is
    /// the scalar the drift and slew channels are defined over; the normal form
    /// is only meaningful on the measure's own domain.
    pub fn normal_form(&self) -> i128 {
        self.terms.iter().map(|(_, _, c)| (*c as i128).abs()).sum()
    }
}

/// The reason a channel was not computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonAligned {
    /// The previous measure's domain.
    pub previous: ResidualDomain,
    /// The current measure's domain.
    pub current: ResidualDomain,
    /// A human-readable explanation, including which parts differ.
    pub reason: String,
}

/// One point of the trajectory channels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelPoint {
    /// The attempt number.
    pub iteration: usize,
    /// `r_t = NF(L_t - R_t)`.
    pub r: i128,
    /// `d_t = r_t - r_{t-1}`, absent at the first point or across a refusal.
    pub d: Option<i128>,
    /// `s_t = d_t - d_{t-1}`, absent until two drifts exist.
    pub s: Option<i128>,
}

/// The full trajectory channel set, with every refusal recorded.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrajectoryChannels {
    /// One point per attempt.
    pub points: Vec<ChannelPoint>,
    /// The refusals, each naming the two domains and why they differ.
    pub refusals: Vec<NonAligned>,
}

impl TrajectoryChannels {
    /// The net drift over the aligned run, when at least two points are aligned.
    pub fn net_drift(&self) -> Option<i128> {
        self.points.last().map(|p| p.r).zip(self.points.first().map(|p| p.r)).map(|(a, b)| a - b)
    }

    /// The number of strictly descending drifts: a scheduler signal, not a
    /// proof of progress.
    pub fn descending_steps(&self) -> usize {
        self.points
            .iter()
            .filter(|p| p.d.map(|d| d < 0).unwrap_or(false))
            .count()
    }
}

/// Compute `r_t`, `d_t`, `s_t` over an ordered list of measures.  A domain
/// change is recorded as a refusal and breaks the differencing chain; the next
/// aligned pair restarts it.
#[allow(clippy::collapsible_if)]
pub fn trajectory_channels(measures: &[ResidualMeasure]) -> TrajectoryChannels {
    let mut out = TrajectoryChannels::default();
    let mut prev_r: Option<i128> = None;
    let mut prev_d: Option<i128> = None;
    for (i, m) in measures.iter().enumerate() {
        let r = m.normal_form();
        let mut d = None;
        let mut s = None;
        if i > 0 {
            let prev = &measures[i - 1];
            if prev.domain == m.domain {
                if let Some(pr) = prev_r {
                    let delta = r - pr;
                    d = Some(delta);
                    if let Some(pd) = prev_d {
                        s = Some(delta - pd);
                    }
                    prev_d = Some(delta);
                }
            } else {
                let reason = format!(
                    "residual domain changed at attempt {}: obligation {:?} -> {:?}, atoms {{{:?}}} -> {{{:?}}}, weights {:?} -> {:?}; subtraction across non-aligned domains is refused",
                    i + 1,
                    prev.domain.obligation,
                    m.domain.obligation,
                    prev.domain.atoms,
                    m.domain.atoms,
                    prev.domain.weights,
                    m.domain.weights
                );
                out.refusals.push(NonAligned {
                    previous: prev.domain.clone(),
                    current: m.domain.clone(),
                    reason,
                });
                prev_d = None;
            }
        }
        out.points.push(ChannelPoint {
            iteration: i + 1,
            r,
            d,
            s,
        });
        prev_r = Some(r);
    }
    out
}

/// The shuffled-residual control.  The residuals are rotated within each group
/// of comparable states (identical domain); the mechanism is otherwise the
/// same.  If the correctly aligned trajectory is not better than the shuffled
/// one, the trajectory channel contributes nothing — a valid finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShuffledControl {
    /// The channels computed with the correct alignment.
    pub correct: TrajectoryChannels,
    /// The channels computed with residuals rotated within each domain group.
    pub shuffled: TrajectoryChannels,
    /// Whether the correct alignment descended strictly more often.
    pub correct_better: bool,
    /// The verdict, stated plainly.
    pub verdict: String,
}

/// Run the shuffled-residual control over an ordered residual sequence.
pub fn shuffled_control(measures: &[ResidualMeasure]) -> ShuffledControl {
    let correct = trajectory_channels(measures);
    // Rotate the measure bodies (r values) within each run of equal domains.
    let mut rotated: Vec<ResidualMeasure> = measures.to_vec();
    let mut start = 0usize;
    while start < rotated.len() {
        let mut end = start + 1;
        while end < rotated.len() && rotated[end].domain == rotated[start].domain {
            end += 1;
        }
        if end - start > 1 {
            let first = rotated[start].terms.clone();
            for k in start + 1..end {
                rotated[k - 1].terms = rotated[k].terms.clone();
            }
            rotated[end - 1].terms = first;
        }
        start = end;
    }
    let shuffled = trajectory_channels(&rotated);
    let correct_better = correct.descending_steps() > shuffled.descending_steps();
    let verdict = if correct_better {
        format!(
            "aligned trajectory has {} descending drift(s), shuffled has {}; alignment carries information",
            correct.descending_steps(),
            shuffled.descending_steps()
        )
    } else {
        format!(
            "aligned trajectory has {} descending drift(s), shuffled has {}; the trajectory contributes nothing",
            correct.descending_steps(),
            shuffled.descending_steps()
        )
    };
    ShuffledControl {
        correct,
        shuffled,
        correct_better,
        verdict,
    }
}

/// Per-mechanism trust state.  Trust is a function of forecast versus observed
/// effect on the unresolved measure; it allocates search budget only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MechanismTrust {
    /// The mechanism name.
    pub mechanism: String,
    /// The number of recorded effects.
    pub observations: usize,
    /// The sum of forecast reductions.
    pub forecast_total: i128,
    /// The sum of observed reductions.
    pub observed_total: i128,
    /// The budget derived from the observations.
    pub budget: usize,
}

/// A ledger of per-mechanism trust.  It has no path to acceptance: the kernel
/// verdict is computed by the [`Prover`], and [`run_loop`] never consults this
/// type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustLedger {
    entries: BTreeMap<String, MechanismTrust>,
}

impl TrustLedger {
    /// Record one forecast and the observed reduction it produced.  A positive
    /// number is a reduction in the unresolved measure.
    pub fn record(&mut self, mechanism: &str, forecast: i128, observed: i128) {
        let entry = self
            .entries
            .entry(mechanism.to_string())
            .or_insert_with(|| MechanismTrust {
                mechanism: mechanism.to_string(),
                observations: 0,
                forecast_total: 0,
                observed_total: 0,
                budget: 1,
            });
        entry.observations += 1;
        entry.forecast_total += forecast;
        entry.observed_total += observed;
        let error = (forecast - observed).unsigned_abs() as i128;
        let scale = forecast.abs().max(1);
        // Accuracy in [0, 1]; the budget is 1..=8 extra attempts.
        let accuracy = (scale - error.min(scale)) as f64 / scale as f64;
        entry.budget = 1 + (accuracy * 7.0).round() as usize;
    }

    /// The budget for a mechanism (at least 1).
    pub fn budget_for(&self, mechanism: &str) -> usize {
        self.entries.get(mechanism).map(|e| e.budget).unwrap_or(1)
    }

    /// The current trust entry, for diagnostics.
    pub fn entry(&self, mechanism: &str) -> Option<&MechanismTrust> {
        self.entries.get(mechanism)
    }

    /// There is deliberately no method that turns trust into acceptance.  This
    /// function exists so the property is testable and named: whatever trust
    /// says, only the kernel can accept a proof.
    pub fn trust_authorises_acceptance(&self, _mechanism: &str) -> bool {
        false
    }
}

/// The outcome of one attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The kernel accepted the candidate.
    Closed,
    /// The kernel refused; the residual is carried verbatim.
    Failed,
}

/// A candidate tactic body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// A short label (`naive`, `carry`), for the trajectory.
    pub label: String,
    /// The tactic text handed to the kernel.
    pub text: String,
}

impl Candidate {
    /// Build a candidate.
    pub fn new(label: &str, text: &str) -> Candidate {
        Candidate {
            label: label.to_string(),
            text: text.to_string(),
        }
    }
}

/// One recorded attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IterationRecord {
    /// 1-based iteration number.
    pub iteration: usize,
    /// The candidate's label.
    pub candidate: String,
    /// The residual the attempt left, verbatim.  Empty when the attempt closed.
    pub residual: String,
    /// The outcome.
    pub outcome: Outcome,
}

/// The full attempt history.
#[derive(Debug, Clone)]
pub struct Trajectory {
    /// One record per attempt.
    pub records: Vec<IterationRecord>,
    /// The candidate the loop stopped with.
    pub final_candidate: Candidate,
    /// Whether the final attempt closed.
    pub closed: bool,
    /// Whether the final candidate was produced by consuming a captured
    /// residual (i.e. it closed on iteration 2 or later after a refinement).
    pub residual_driven: bool,
}

/// The caller's interface to the kernel.
pub trait Prover {
    /// Try `candidate`.  On success return `Ok(())`; on failure return the
    /// residual goal + hypotheses **verbatim**.
    fn attempt(&mut self, candidate: &Candidate) -> Result<(), String>;
}

/// Run the bounded loop.
///
/// `refine` receives the verbatim residual and the failed candidate and may
/// propose the next candidate; returning `None` stops the loop (no refinement
/// is known).  `max_iterations` is clamped to at least 1 and should be small
/// (3 by default): each iteration is a kernel run.
pub fn run_loop<P, F>(
    prover: &mut P,
    initial: Candidate,
    max_iterations: usize,
    mut refine: F,
) -> Trajectory
where
    P: Prover,
    F: FnMut(&str, &Candidate) -> Option<Candidate>,
{
    let max_iterations = max_iterations.max(1);
    let mut records = Vec::new();
    let mut candidate = initial;
    let mut residual_driven = false;
    let mut closed = false;
    let mut iteration = 0usize;
    loop {
        iteration += 1;
        match prover.attempt(&candidate) {
            Ok(()) => {
                records.push(IterationRecord {
                    iteration,
                    candidate: candidate.label.clone(),
                    residual: String::new(),
                    outcome: Outcome::Closed,
                });
                closed = true;
                break;
            }
            Err(residual) => {
                records.push(IterationRecord {
                    iteration,
                    candidate: candidate.label.clone(),
                    residual: residual.clone(),
                    outcome: Outcome::Failed,
                });
                if iteration >= max_iterations {
                    break;
                }
                match refine(&residual, &candidate) {
                    Some(next) => {
                        candidate = next;
                        residual_driven = true;
                    }
                    None => break,
                }
            }
        }
    }
    Trajectory {
        records,
        final_candidate: candidate,
        closed,
        residual_driven,
    }
}

/// Render a trajectory as a stable, line-oriented record (the artefact the
/// receipt quotes).
pub fn render_trajectory(trajectory: &Trajectory) -> String {
    let mut out = String::new();
    for r in &trajectory.records {
        out.push_str(&format!(
            "iteration {} candidate={} outcome={:?}\n",
            r.iteration, r.candidate, r.outcome
        ));
        if !r.residual.is_empty() {
            for line in r.residual.lines() {
                out.push_str(&format!("  residual| {line}\n"));
            }
        }
    }
    out.push_str(&format!(
        "final candidate={} closed={} residual_driven={}\n",
        trajectory.final_candidate.label, trajectory.closed, trajectory.residual_driven
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A prover that refuses the `naive` candidate with a fixed residual and
    /// accepts `carry`.
    struct FakeProver {
        calls: usize,
    }

    impl Prover for FakeProver {
        fn attempt(&mut self, candidate: &Candidate) -> Result<(), String> {
            self.calls += 1;
            if candidate.label == "naive" {
                Err("1 [`n < 2 EXP 64`]\n2 [`a < 2 EXP (64 * n)`]\n\
                    goal: 2 EXP (c MOD 64) * lowdigits a (i + 1) = \
                    bignum_from_memory (z,i + 1) s"
                    .to_string())
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn iteration_one_fails_and_two_closes() {
        let mut prover = FakeProver { calls: 0 };
        let t = run_loop(
            &mut prover,
            Candidate::new("naive", "naive-tactic"),
            3,
            |residual, _prev| {
                // A refinement must actually consume the captured residual.
                assert!(residual.contains("2 EXP (c MOD 64) * lowdigits"));
                Some(Candidate::new("carry", "carry-tactic"))
            },
        );
        assert_eq!(t.records.len(), 2);
        assert_eq!(t.records[0].outcome, Outcome::Failed);
        assert!(t.records[0].residual.contains("lowdigits a (i + 1)"));
        assert_eq!(t.records[1].outcome, Outcome::Closed);
        assert!(t.closed);
        assert!(t.residual_driven);
        assert_eq!(t.final_candidate.label, "carry");
        let rendered = render_trajectory(&t);
        assert!(rendered.contains("iteration 1 candidate=naive outcome=Failed"));
        assert!(rendered.contains("residual| goal:"));
        assert!(rendered.contains("residual_driven=true"));
    }

    #[test]
    fn first_attempt_close_is_not_residual_driven() {
        struct Always;
        impl Prover for Always {
            fn attempt(&mut self, _: &Candidate) -> Result<(), String> {
                Ok(())
            }
        }
        let mut p = Always;
        let t = run_loop(&mut p, Candidate::new("naive", ""), 3, |_, _| None);
        assert!(t.closed);
        assert!(!t.residual_driven);
        assert_eq!(t.records.len(), 1);
    }

    #[test]
    fn no_refinement_stops_the_loop() {
        let mut prover = FakeProver { calls: 0 };
        let t = run_loop(
            &mut prover,
            Candidate::new("naive", ""),
            3,
            |_, _| None,
        );
        assert!(!t.closed);
        assert!(!t.residual_driven);
        assert_eq!(t.records.len(), 1);
        assert_eq!(prover.calls, 1);
    }

    #[test]
    fn the_loop_is_bounded() {
        struct Never;
        impl Prover for Never {
            fn attempt(&mut self, _: &Candidate) -> Result<(), String> {
                Err("residual".to_string())
            }
        }
        let mut p = Never;
        let t = run_loop(
            &mut p,
            Candidate::new("naive", ""),
            3,
            |_, _| Some(Candidate::new("again", "")),
        );
        assert!(!t.closed);
        assert_eq!(t.records.len(), 3);
        assert!(t.residual_driven);
    }

    // ---- T7.4: trajectory channels ----

    fn measure(obligation: &str, terms: &[(&str, usize, i64)]) -> ResidualMeasure {
        ResidualMeasure::with_basis(
            obligation,
            &["z@0", "a@0", "c@1"],
            &[0, 1],
            terms,
        )
    }

    #[test]
    fn drift_and_slew_are_computed_on_an_aligned_domain() {
        let measures = vec![
            measure("back", &[("z@0", 0, 1), ("a@0", 0, -1), ("c@1", 1, -1)]),
            measure("back", &[("z@0", 0, 1), ("a@0", 0, -1)]),
            measure("back", &[("z@0", 0, 1)]),
        ];
        let ch = trajectory_channels(&measures);
        assert!(ch.refusals.is_empty());
        assert_eq!(ch.points[0].r, 3);
        assert_eq!(ch.points[1].r, 2);
        assert_eq!(ch.points[2].r, 1);
        assert_eq!(ch.points[1].d, Some(-1));
        assert_eq!(ch.points[2].d, Some(-1));
        assert_eq!(ch.points[2].s, Some(0));
        assert_eq!(ch.descending_steps(), 2);
        assert_eq!(ch.net_drift(), Some(-2));
    }

    #[test]
    fn subtraction_across_non_aligned_domains_is_refused() {
        let measures = vec![
            measure("back", &[("z@0", 0, 1), ("c@1", 1, -1)]),
            // Different obligation and basis: the exit goal.
            ResidualMeasure::with_basis(
                "exit",
                &["x", "dv"],
                &[0],
                &[("x", 0, 1), ("dv", 0, -1)],
            ),
            ResidualMeasure::with_basis("exit", &["x", "dv"], &[0], &[("x", 0, 1)]),
        ];
        let ch = trajectory_channels(&measures);
        assert_eq!(ch.refusals.len(), 1, "{:?}", ch.refusals);
        assert!(ch.refusals[0].reason.contains("domain changed"));
        assert!(ch.refusals[0].reason.contains("refused"));
        assert_eq!(ch.points[1].d, None, "no drift across a domain change");
        assert_eq!(ch.points[2].d, Some(-1), "differencing restarts aligned");
    }

    #[test]
    fn shuffled_control_reports_plainly() {
        let measures = vec![
            measure("back", &[("z@0", 0, 1), ("a@0", 0, -1), ("c@1", 1, -1)]),
            measure("back", &[("z@0", 0, 1), ("a@0", 0, -1)]),
            measure("back", &[("z@0", 0, 1)]),
        ];
        let control = shuffled_control(&measures);
        assert_eq!(control.correct.descending_steps(), 2);
        // Rotating the residual bodies gives 3, 1, 2: one descent, one rise.
        assert_eq!(control.shuffled.descending_steps(), 1);
        assert!(control.correct_better);
        assert!(control.verdict.contains("alignment carries information"));
    }

    #[test]
    fn shuffled_control_admits_a_null_result() {
        // A flat sequence: the correct and shuffled trajectories are identical,
        // so the control must say the trajectory contributes nothing.
        let measures = vec![
            measure("back", &[("z@0", 0, 1)]),
            measure("back", &[("z@0", 0, 1)]),
            measure("back", &[("z@0", 0, 1)]),
        ];
        let control = shuffled_control(&measures);
        assert!(!control.correct_better);
        assert!(control.verdict.contains("contributes nothing"));
    }

    // ---- T7.5: trust is budget, never authorisation ----

    #[test]
    fn trust_allocates_budget_from_forecast_vs_observed() {
        let mut ledger = TrustLedger::default();
        ledger.record("refine", 4, 4);
        assert!(ledger.budget_for("refine") >= 1);
        assert_eq!(ledger.entry("refine").unwrap().observations, 1);
        // An inaccurate forecast cannot increase the budget beyond the cap.
        let mut bad = TrustLedger::default();
        bad.record("refine", 100, 0);
        assert!(bad.budget_for("refine") <= 8);
        // A mechanism with no observations has the minimum budget.
        assert_eq!(ledger.budget_for("unseen"), 1);
    }

    #[test]
    fn trust_cannot_authorise_acceptance() {
        struct Refusing;
        impl Prover for Refusing {
            fn attempt(&mut self, _: &Candidate) -> Result<(), String> {
                Err("kernel refused".to_string())
            }
        }
        let mut ledger = TrustLedger::default();
        for _ in 0..1_000 {
            ledger.record("refine", 4, 4);
        }
        assert!(ledger.entry("refine").unwrap().budget >= 1);
        // However high the trust, the acceptance decision is the kernel's.
        assert!(!ledger.trust_authorises_acceptance("refine"));
        let mut prover = Refusing;
        let t = run_loop(
            &mut prover,
            Candidate::new("naive", ""),
            ledger.budget_for("refine").min(3),
            |_, _| Some(Candidate::new("again", "")),
        );
        assert!(!t.closed, "trust must not turn a kernel refusal into a close");
        assert!(!t.residual_driven || !t.closed);
    }
}

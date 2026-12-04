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
}

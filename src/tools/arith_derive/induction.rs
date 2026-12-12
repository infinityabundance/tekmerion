//! Typed induction-obligation routing (T11.91.4).
//!
//! A generated `ENSURES_WHILE_*_TAC` application leaves its premises as a
//! *fixed sequence* of subgoals (boundary side condition, initialisation,
//! preservation, back edge, exit).  The earlier cmadd candidate drove the
//! sequence with positional `ALL_TAC`s, so a transformation intended for the
//! exit landed on the first available slot — the initialisation premise
//! (`.bench/xcii530`, receipt `xcii526-cmadd-tail-terminal.md` §9, 5 → 7
//! subgoals).
//!
//! This module replaces "the next `ALL_TAC`" with a named obligation.  A caller
//! asks for [`InductionObligation::Exit`]; the selector finds the unique branch
//! that carries that identity and refuses by name when it cannot:
//!
//! * [`select_obligation`] locates a target inside a generated obligation
//!   context and returns its position only when it occurs **exactly once**;
//! * [`identify_obligation`] classifies a subgoal from its pre/post program
//!   counters (content, never position);
//! * [`padown_obligations`] is the decoded contract of
//!   `ENSURES_WHILE_PADOWN_TAC`, in the order the tactic emits its premises.
//!
//! Every failure is typed ([`ObligationRouteError`]); nothing falls back to the
//! first slot.  The generated cmadd tactic keeps the exit goal untouched when
//! the route is refused, and prints the typed refusal.

use std::fmt;

/// A boundary side condition that distinguishes the tactic's arithmetic guard
/// from its induction premises.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BoundaryCondition {
    /// The loop count is non-zero (`0 < count`), the `a < b` premise of
    /// `ENSURES_WHILE_PADOWN_TAC`.
    NonZeroCount { count: String },
    /// The zero-trip path (`count = 0`), handled before the induction tactic.
    ZeroTrip { count: String },
    /// The single-trip path (`count = 1`), handled before the induction tactic.
    SingleTrip { count: String },
}

impl fmt::Display for BoundaryCondition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BoundaryCondition::NonZeroCount { count } => {
                write!(f, "0 < {count}")
            }
            BoundaryCondition::ZeroTrip { count } => write!(f, "{count} = 0"),
            BoundaryCondition::SingleTrip { count } => write!(f, "{count} = 1"),
        }
    }
}

/// The identity of one subgoal produced by a loop-induction tactic.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InductionObligation {
    /// `precondition → loopinvariant b` at the loop head.
    Initialisation,
    /// `loopinvariant (i+1) → loopinvariant i` over the body (counter advances).
    Preservation,
    /// `loopinvariant i` at the test back to the head with the same index.
    BackEdge,
    /// `loopinvariant a` at the test → the statement's postcondition.
    Exit,
    /// A well-foundedness/termination obligation, when the tactic emits one
    /// separately from the boundary case.
    Termination,
    /// A boundary side condition (the non-zero count guard, or a pre-split
    /// zero/single trip case).
    BoundaryCase(BoundaryCondition),
}

impl InductionObligation {
    /// The stable, human-readable name used in route diagnostics.
    pub fn token(&self) -> String {
        match self {
            InductionObligation::Initialisation => "initialisation".to_string(),
            InductionObligation::Preservation => "preservation".to_string(),
            InductionObligation::BackEdge => "back-edge".to_string(),
            InductionObligation::Exit => "exit".to_string(),
            InductionObligation::Termination => "termination".to_string(),
            InductionObligation::BoundaryCase(condition) => {
                format!("boundary[{condition}]")
            }
        }
    }

    /// A boundary case is not an induction premise; it is a side condition.
    pub fn is_boundary(&self) -> bool {
        matches!(self, InductionObligation::BoundaryCase(_))
    }
}

impl fmt::Display for InductionObligation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.token())
    }
}

/// Why a route was refused.  Every variant is a refusal, never a default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObligationRouteError {
    /// The target identity does not occur in the supplied context.
    NotFound { target: InductionObligation },
    /// The target identity occurs more than once, so the branch is ambiguous.
    Ambiguous {
        target: InductionObligation,
        occurrences: usize,
    },
    /// The proof state does not determine a unique obligation.
    Unsupported { detail: String },
}

impl fmt::Display for ObligationRouteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ObligationRouteError::NotFound { target } => {
                write!(f, "no branch carries the {} obligation", target.token())
            }
            ObligationRouteError::Ambiguous {
                target,
                occurrences,
            } => write!(
                f,
                "the {} obligation is ambiguous ({occurrences} branches carry it)",
                target.token()
            ),
            ObligationRouteError::Unsupported { detail } => {
                write!(f, "the obligation is unidentified: {detail}")
            }
        }
    }
}

impl std::error::Error for ObligationRouteError {}

/// The decoded structural facts of the loop a `WHILE` tactic was applied to.
/// These are read from the decoded control flow, never from subgoal order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InductionContext {
    /// The statement's entry program counter.
    pub entry_pc: i64,
    /// The loop head (`pc1`).
    pub head_pc: i64,
    /// The loop test (`pc2`).
    pub test_pc: i64,
    /// The statement's exit program counter.
    pub exit_pc: i64,
}

/// A content descriptor of one generated subgoal.  Identity comes from the
/// pre/post program counters and whether the post-state is the statement's
/// final state — never from the subgoal's index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObligationState {
    /// Program counter of the subgoal's pre-state.
    pub pre_pc: i64,
    /// Program counter of the subgoal's post-state.
    pub post_pc: i64,
    /// `true` when the post-state is the statement's postcondition.
    pub final_state: bool,
}

/// The ordered obligation contract of `ENSURES_WHILE_PADOWN_TAC`, in the exact
/// order the tactic emits its premises.  This is a property of the tactic, not
/// of any particular goal: the caller supplies the decoded loop count so the
/// boundary condition is named, not numbered.
pub fn padown_obligations(count: &str) -> Vec<InductionObligation> {
    vec![
        InductionObligation::BoundaryCase(BoundaryCondition::NonZeroCount {
            count: count.to_string(),
        }),
        InductionObligation::Initialisation,
        InductionObligation::Preservation,
        InductionObligation::BackEdge,
        InductionObligation::Exit,
    ]
}

/// The ordered obligation contract of `ENSURES_WHILE_PAUP_TAC` (the same
/// premises as the downward variant; kept separate so an upward caller does not
/// accidentally share a count string).
pub fn paup_obligations(count: &str) -> Vec<InductionObligation> {
    padown_obligations(count)
}

/// Select `target` inside `obligations` by identity.  Fail-closed: the target
/// must occur exactly once, so a permuted context still routes by identity and
/// a duplicated or missing obligation is refused rather than applied.
pub fn select_obligation(
    obligations: &[InductionObligation],
    target: &InductionObligation,
) -> Result<usize, ObligationRouteError> {
    let mut first = None;
    let mut occurrences = 0usize;
    for (index, obligation) in obligations.iter().enumerate() {
        if obligation == target {
            occurrences += 1;
            if first.is_none() {
                first = Some(index);
            }
        }
    }
    match (first, occurrences) {
        (Some(index), 1) => Ok(index),
        (_, occurrences) if occurrences > 1 => Err(ObligationRouteError::Ambiguous {
            target: target.clone(),
            occurrences,
        }),
        _ => Err(ObligationRouteError::NotFound {
            target: target.clone(),
        }),
    }
}

/// Place `routed` at the unique `target` obligation and `default` in every
/// other slot, preserving the tactic's own subgoal order.  Returns the branch
/// list and the selected position.  Fail-closed on a missing or ambiguous
/// target.
pub fn route_obligation(
    obligations: &[InductionObligation],
    target: &InductionObligation,
    routed: &str,
    default: &str,
) -> Result<(usize, Vec<String>), ObligationRouteError> {
    let index = select_obligation(obligations, target)?;
    let mut branches: Vec<String> = obligations.iter().map(|_| default.to_string()).collect();
    branches[index] = routed.to_string();
    Ok((index, branches))
}

/// Classify a subgoal into an obligation from its content.  The classification
/// is unambiguous only when exactly one obligation matches; an overlapping or
/// empty match is refused.
pub fn identify_obligation(
    context: &InductionContext,
    state: &ObligationState,
) -> Result<InductionObligation, ObligationRouteError> {
    let mut matches: Vec<InductionObligation> = Vec::new();

    if state.final_state {
        // The only generated premise whose post-state is the statement's
        // postcondition is the exit premise (from the loop test).
        if state.pre_pc == context.test_pc {
            matches.push(InductionObligation::Exit);
        }
    } else {
        if state.pre_pc == context.entry_pc && state.post_pc == context.head_pc {
            matches.push(InductionObligation::Initialisation);
        }
        if state.pre_pc == context.head_pc && state.post_pc == context.test_pc {
            matches.push(InductionObligation::Preservation);
        }
        if state.pre_pc == context.test_pc && state.post_pc == context.head_pc {
            matches.push(InductionObligation::BackEdge);
        }
        if state.pre_pc == context.head_pc && state.post_pc == context.head_pc {
            // A self-loop is not any of the four premises; refuse rather than
            // guess whether it is a preservation or a back edge.
            matches.push(InductionObligation::Termination);
        }
    }

    match matches.len() {
        1 => Ok(matches.pop().expect("one match")),
        0 => Err(ObligationRouteError::Unsupported {
            detail: format!(
                "no obligation has pre_pc={} post_pc={} final_state={} in context entry={} head={} test={} exit={}",
                state.pre_pc,
                state.post_pc,
                state.final_state,
                context.entry_pc,
                context.head_pc,
                context.test_pc,
                context.exit_pc
            ),
        }),
        _ => Err(ObligationRouteError::Unsupported {
            detail: format!(
                "pre_pc={} post_pc={} final_state={} matches {} obligations",
                state.pre_pc,
                state.post_pc,
                state.final_state,
                matches.len()
            ),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_padown_contract_names_the_exit_last() {
        let obligations = padown_obligations("MIN p n - 1");
        assert_eq!(obligations.len(), 5);
        assert_eq!(
            obligations[0],
            InductionObligation::BoundaryCase(BoundaryCondition::NonZeroCount {
                count: "MIN p n - 1".to_string()
            })
        );
        assert_eq!(obligations[1], InductionObligation::Initialisation);
        assert_eq!(obligations[2], InductionObligation::Preservation);
        assert_eq!(obligations[3], InductionObligation::BackEdge);
        assert_eq!(obligations[4], InductionObligation::Exit);
        assert_eq!(
            select_obligation(&obligations, &InductionObligation::Exit),
            Ok(4)
        );
    }

    #[test]
    fn a_permuted_context_still_routes_to_the_exit() {
        // Deliberately permuted: the exit is first, not last.
        let permuted = vec![
            InductionObligation::Exit,
            InductionObligation::BackEdge,
            InductionObligation::BoundaryCase(BoundaryCondition::NonZeroCount {
                count: "count".to_string(),
            }),
            InductionObligation::Preservation,
            InductionObligation::Initialisation,
        ];
        assert_eq!(
            select_obligation(&permuted, &InductionObligation::Exit),
            Ok(0)
        );
        let (index, branches) =
            route_obligation(&permuted, &InductionObligation::Exit, "EXIT_TAC", "ALL_TAC")
                .expect("exit is present exactly once");
        assert_eq!(index, 0);
        assert_eq!(branches[0], "EXIT_TAC");
        assert!(branches[1..].iter().all(|branch| branch == "ALL_TAC"));
    }

    #[test]
    fn a_missing_obligation_is_refused() {
        let wrong = vec![
            InductionObligation::Initialisation,
            InductionObligation::Preservation,
            InductionObligation::BackEdge,
        ];
        assert_eq!(
            select_obligation(&wrong, &InductionObligation::Exit),
            Err(ObligationRouteError::NotFound {
                target: InductionObligation::Exit
            })
        );
        assert!(route_obligation(&wrong, &InductionObligation::Exit, "X", "Y").is_err());
    }

    #[test]
    fn an_ambiguous_obligation_is_refused() {
        let duplicated = vec![
            InductionObligation::Exit,
            InductionObligation::Initialisation,
            InductionObligation::Exit,
        ];
        assert_eq!(
            select_obligation(&duplicated, &InductionObligation::Exit),
            Err(ObligationRouteError::Ambiguous {
                target: InductionObligation::Exit,
                occurrences: 2
            })
        );
        assert!(route_obligation(&duplicated, &InductionObligation::Exit, "X", "Y").is_err());
    }

    #[test]
    fn the_proof_state_identifies_each_premise_by_content() {
        let context = InductionContext {
            entry_pc: 1,
            head_pc: 0x2d,
            test_pc: 0x4e,
            exit_pc: 0x7e,
        };
        let cases = [
            (
                ObligationState {
                    pre_pc: 1,
                    post_pc: 0x2d,
                    final_state: false,
                },
                InductionObligation::Initialisation,
            ),
            (
                ObligationState {
                    pre_pc: 0x2d,
                    post_pc: 0x4e,
                    final_state: false,
                },
                InductionObligation::Preservation,
            ),
            (
                ObligationState {
                    pre_pc: 0x4e,
                    post_pc: 0x2d,
                    final_state: false,
                },
                InductionObligation::BackEdge,
            ),
            (
                ObligationState {
                    pre_pc: 0x4e,
                    post_pc: 0x7e,
                    final_state: true,
                },
                InductionObligation::Exit,
            ),
        ];
        for (state, expected) in cases {
            assert_eq!(identify_obligation(&context, &state), Ok(expected));
        }
    }

    #[test]
    fn an_unidentifiable_proof_state_is_refused() {
        let context = InductionContext {
            entry_pc: 1,
            head_pc: 0x2d,
            test_pc: 0x4e,
            exit_pc: 0x7e,
        };
        // An unrelated pre/post pair matches nothing.
        let unknown = ObligationState {
            pre_pc: 0x99,
            post_pc: 0x9a,
            final_state: false,
        };
        assert!(matches!(
            identify_obligation(&context, &unknown),
            Err(ObligationRouteError::Unsupported { .. })
        ));
        // A final state that does not start at the test is not the exit.
        let wrong_exit = ObligationState {
            pre_pc: 0x2d,
            post_pc: 0x7e,
            final_state: true,
        };
        assert!(matches!(
            identify_obligation(&context, &wrong_exit),
            Err(ObligationRouteError::Unsupported { .. })
        ));
    }
}

//! N1 pilot conformance: determinism, budget behaviour, residual read-out, and
//! the honesty contract of the holes instrument.
//!
//! The fixtures are the same committed certificates `tests/native.rs` uses. The
//! search never invokes a solver; the only external decision is `native::check`
//! on a converted certificate.

use tekmerion::native::{BlobKind, Certificate, Rule, Term};
use tekmerion::tools::holes::{
    premises_from_certificates, search, term_size, HolesError, Policy, Premise, Search,
    SearchOutcome, Verdict,
};

const ADD_COMM_CERT: &str = include_str!("fixtures/native/add_comm_8.cert");
const SUB_ADD_CERT: &str = include_str!("fixtures/native/sub_add_64.cert");

fn var(width: u32, name: &str) -> Term {
    Term::var(width, name).expect("canonical variable name")
}

fn eq(left: Term, right: Term) -> Term {
    Term::eq(left, right).expect("equal widths")
}

fn add(left: Term, right: Term) -> Term {
    Term::add(left, right).expect("equal widths")
}

fn sub(left: Term, right: Term) -> Term {
    Term::sub(left, right).expect("equal widths")
}

fn fixture_certificates() -> (Certificate, Certificate) {
    (
        Certificate::parse(ADD_COMM_CERT).expect("add_comm_8 fixture parses"),
        Certificate::parse(SUB_ADD_CERT).expect("sub_add_64 fixture parses"),
    )
}

fn premises() -> Vec<Premise> {
    let (add_comm, sub_add) = fixture_certificates();
    premises_from_certificates(&[&add_comm, &sub_add]).expect("fixtures yield bitblast premises")
}

fn theorem(cert: &Certificate) -> Term {
    cert.step(cert.theorem_id())
        .expect("the fixture names its theorem step")
        .conclusion()
        .clone()
}

/// The pilot goals: two fixture identities, three congruence/symmetry goals, and
/// two probes that are not reachable within this premise set.
fn goals() -> Vec<(&'static str, Term)> {
    let (add_comm_cert, sub_add_cert) = fixture_certificates();
    let x8 = var(8, "x");
    let y8 = var(8, "y");
    let z8 = var(8, "z");
    let w8 = var(8, "w");
    let v8 = var(8, "v");
    let x64 = var(64, "x");
    let y64 = var(64, "y");
    let z64 = var(64, "z");

    let dif64 = sub(add(x64.clone(), y64.clone()), y64.clone());

    vec![
        ("add_comm_8", theorem(&add_comm_cert)),
        ("sub_add_64", theorem(&sub_add_cert)),
        (
            "congr_add_comm_8",
            eq(
                add(add(x8.clone(), y8.clone()), z8.clone()),
                add(add(y8.clone(), x8.clone()), z8.clone()),
            ),
        ),
        (
            "congr_sub_add_64",
            eq(
                add(dif64.clone(), z64.clone()),
                add(x64.clone(), z64.clone()),
            ),
        ),
        ("sym_sub_add_64", eq(x64.clone(), dif64)),
        ("probe_x_eq_y_bv8", eq(x8.clone(), y8.clone())),
        ("probe_frontier_8", eq(add(y8, x8), add(add(z8, w8), v8))),
    ]
}

fn reachable_goal_names() -> [&'static str; 5] {
    [
        "add_comm_8",
        "sub_add_64",
        "congr_add_comm_8",
        "congr_sub_add_64",
        "sym_sub_add_64",
    ]
}

fn find(name: &str, goals: &[(&'static str, Term)]) -> Term {
    goals
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, goal)| goal.clone())
        .unwrap_or_else(|| panic!("no pilot goal named {name}"))
}

const POLICIES: [Policy; 2] = [Policy::GoalSize, Policy::Residual];

// ---------------------------------------------------------------------------
// Determinism and termination
// ---------------------------------------------------------------------------

#[test]
fn search_is_deterministic() {
    let premises = premises();
    let goals = goals();
    for (name, goal) in &goals {
        for policy in POLICIES {
            for budget in [0usize, 1, 2, 3, 4, 8, 16] {
                let first = search(goal, &premises, policy, budget);
                let second = search(goal, &premises, policy, budget);
                assert_eq!(
                    first.table_row(name, &premises),
                    second.table_row(name, &premises),
                    "{name} {policy:?} budget {budget}: rows differ between runs"
                );
                assert_eq!(first.term, second.term, "{name} {policy:?} budget {budget}");
                assert_eq!(first.residual, second.residual);
                assert_eq!(first.expanded, second.expanded);
            }
        }
    }
}

#[test]
fn both_policies_terminate_at_a_declared_budget() {
    let premises = premises();
    let goals = goals();
    for (name, goal) in &goals {
        for policy in POLICIES {
            for budget in 0..=16 {
                let outcome = search(goal, &premises, policy, budget);
                assert!(
                    outcome.expanded <= budget,
                    "{name} {policy:?}: expanded {} exceeds budget {budget}",
                    outcome.expanded
                );
                assert!(
                    outcome.complete || outcome.stuck || outcome.expanded == budget,
                    "{name} {policy:?} budget {budget}: stopped without being complete, \
                     stuck, or out of budget (expanded {})",
                    outcome.expanded
                );
                assert_eq!(outcome.complete, outcome.term.is_complete());
                assert_eq!(outcome.residual, outcome.term.residual(&premises));
            }
        }
    }
}

/// The budget is a maximum, not a target: a run at a larger budget extends the
/// run at a smaller one, so completeness cannot be lost by spending more.
#[test]
fn completeness_is_monotone_in_budget() {
    let premises = premises();
    let goals = goals();
    for (name, goal) in &goals {
        for policy in POLICIES {
            let mut previous: Option<SearchOutcome> = None;
            for budget in 0..=20 {
                let outcome = search(goal, &premises, policy, budget);
                if let Some(earlier) = previous {
                    if earlier.complete {
                        assert!(
                            outcome.complete,
                            "{name} {policy:?}: complete at a smaller budget, incomplete at {budget}"
                        );
                        assert_eq!(
                            outcome.term, earlier.term,
                            "{name} {policy:?} budget {budget}"
                        );
                        assert_eq!(
                            outcome.residual, earlier.residual,
                            "{name} {policy:?} budget {budget}"
                        );
                        assert_eq!(outcome.expanded, earlier.expanded);
                    }
                }
                previous = Some(outcome);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Residual read-out
// ---------------------------------------------------------------------------

#[test]
fn residual_matches_hand_computation() {
    let premises = premises();
    let goals = goals();

    // `(x + y) = (y + x)` closes with one bitblast expansion.
    let add_comm = find("add_comm_8", &goals);
    let closed = search(&add_comm, &premises, Policy::GoalSize, 1);
    assert!(closed.complete);
    assert_eq!(closed.expanded, 1);
    assert_eq!(closed.term.size(), 1);
    assert_eq!(closed.residual.holes, 0);
    assert_eq!(closed.residual.hole_type_complexity, 0);
    assert!(closed.residual.failure_pairs.is_empty());

    // `((x+y)+z) = ((y+x)+z)` needs one congruence step. At budget one the only
    // hole is `(x+y) = (y+x)`: 7 constructors, one premise (the bv64 one) fails.
    let congr = find("congr_add_comm_8", &goals);
    let open = search(&congr, &premises, Policy::GoalSize, 1);
    assert!(!open.complete);
    assert_eq!(open.expanded, 1);
    assert_eq!(open.term.size(), 2, "Congr + Hole");
    assert_eq!(open.residual.holes, 1);
    assert_eq!(open.residual.hole_type_complexity, 7);
    assert_eq!(open.residual.failure_pairs.len(), 1);

    let hole_goal = open.term.holes()[0].1.clone();
    assert_eq!(
        hole_goal.render(),
        "(eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))"
    );
    assert_eq!(term_size(&hole_goal), 7);
    let (failed_goal, failed_premise) = &open.residual.failure_pairs[0];
    assert_eq!(failed_goal, &hole_goal);
    assert!(
        failed_premise.render().starts_with("(eq bv64"),
        "the failed premise is the 64-bit one: {}",
        failed_premise.render()
    );

    // With one more expansion the premise closes the hole.
    let complete = search(&congr, &premises, Policy::GoalSize, 2);
    assert!(complete.complete);
    assert_eq!(complete.expanded, 2);
    assert_eq!(complete.term.size(), 2);
    assert_eq!(complete.residual.holes, 0);
}

#[test]
fn budget_zero_leaves_exactly_the_root_hole() {
    let premises = premises();
    let goals = goals();
    for (name, goal) in &goals {
        for policy in POLICIES {
            let outcome = search(goal, &premises, policy, 0);
            assert!(!outcome.complete, "{name}");
            assert_eq!(outcome.expanded, 0);
            assert_eq!(outcome.term.size(), 1);
            assert_eq!(outcome.residual.holes, 1);
            assert_eq!(outcome.residual.hole_type_complexity, term_size(goal));
            assert_eq!(outcome.residual.size, 1);
        }
    }
}

/// A finding, not a bug: expanding a hole by `trans` replaces it with **two**
/// holes, so `holes` is not monotone in the budget even though completeness is.
#[test]
fn hole_count_is_not_monotone_in_budget() {
    let premises = premises();
    let goals = goals();
    let probe = find("probe_x_eq_y_bv8", &goals);
    for policy in POLICIES {
        let one = search(&probe, &premises, policy, 1);
        let two = search(&probe, &premises, policy, 2);
        assert_eq!(one.residual.holes, 1);
        assert_eq!(two.residual.holes, 2);
        assert!(two.residual.hole_type_complexity > one.residual.hole_type_complexity);
    }

    // And the count can fall again later, so the sequence is not monotone in
    // either direction: 1, 2, 3 (budget 8), 2 (budget 16).
    let eight = search(&probe, &premises, Policy::GoalSize, 8);
    let sixteen = search(&probe, &premises, Policy::GoalSize, 16);
    assert_eq!(eight.residual.holes, 3);
    assert_eq!(sixteen.residual.holes, 2);
}

// ---------------------------------------------------------------------------
// The honesty contract
// ---------------------------------------------------------------------------

#[test]
fn complete_derivations_pass_the_native_checker() {
    let premises = premises();
    let goals = goals();
    for name in reachable_goal_names() {
        let goal = find(name, &goals);
        for policy in POLICIES {
            let outcome = search(&goal, &premises, policy, 16);
            assert!(
                outcome.complete,
                "{name} {policy:?} should reach a complete derivation"
            );
            match outcome.verify(&premises) {
                Verdict::Accepted {
                    proposition,
                    digest,
                } => {
                    assert_eq!(proposition, goal.render(), "{name} {policy:?}");
                    assert!(!digest.is_empty());
                }
                other => panic!("{name} {policy:?}: the checker did not accept: {other:?}"),
            }
        }
    }
}

#[test]
fn partial_derivations_never_report_acceptance() {
    let premises = premises();
    let goals = goals();
    for name in ["probe_x_eq_y_bv8", "probe_frontier_8"] {
        let goal = find(name, &goals);
        for policy in POLICIES {
            for budget in [0usize, 1, 2, 4, 8, 16] {
                let outcome = search(&goal, &premises, policy, budget);
                assert!(!outcome.complete, "{name} {policy:?} budget {budget}");
                assert_eq!(
                    outcome.verify(&premises),
                    Verdict::Incomplete {
                        holes: outcome.residual.holes
                    },
                    "{name} {policy:?} budget {budget}: a partial derivation must not be accepted"
                );
                assert!(matches!(
                    outcome.term.to_certificate(&premises),
                    Err(HolesError::Incomplete { .. })
                ));
            }
        }
    }
}

/// A complete derivation is not "proved" either: the conversion is structural,
/// and the checker still decides. Here the premise associates the goal with the
/// wrong CNF, the search completes, and the checker refuses it.
#[test]
fn checker_rejects_a_complete_derivation_with_a_substituted_premise() {
    let (cert, _) = fixture_certificates();
    let step = cert
        .step(cert.theorem_id())
        .expect("the fixture names its theorem step");
    let Rule::Bitblast { cnf, lrat } = step.rule() else {
        panic!("the add_comm_8 fixture theorem is a bitblast step");
    };
    let cnf_blob = cert
        .blob(*cnf, BlobKind::Cnf)
        .expect("the referenced CNF blob")
        .clone();
    let lrat_blob = cert
        .blob(*lrat, BlobKind::Lrat)
        .expect("the referenced LRAT blob")
        .clone();

    let goal = eq(var(8, "x"), var(8, "y"));
    let bogus = Premise::new(goal.clone(), cnf_blob, lrat_blob)
        .expect("the premise is structurally a premise");
    let premises = vec![bogus];

    let outcome = search(&goal, &premises, Policy::GoalSize, 4);
    assert!(
        outcome.complete,
        "the search believes the premise closes the goal"
    );
    match outcome.verify(&premises) {
        Verdict::Rejected { error } => {
            assert!(
                error.contains("R-N51"),
                "the checker refuses the substituted CNF: {error}"
            );
        }
        other => panic!("a substituted premise must not be accepted: {other:?}"),
    }
}

#[test]
fn premise_construction_checks_kinds_and_propositions() {
    let (cert, _) = fixture_certificates();
    let step = cert
        .step(cert.theorem_id())
        .expect("the fixture names its theorem step");
    let Rule::Bitblast { cnf, lrat } = step.rule() else {
        panic!("the add_comm_8 fixture theorem is a bitblast step");
    };
    let cnf_blob = cert.blob(*cnf, BlobKind::Cnf).expect("CNF blob").clone();
    let lrat_blob = cert.blob(*lrat, BlobKind::Lrat).expect("LRAT blob").clone();

    // Swapped kinds are refused.
    assert!(Premise::new(
        step.conclusion().clone(),
        lrat_blob.clone(),
        cnf_blob.clone()
    )
    .is_err());
    // A word-sorted "proposition" is refused.
    assert!(Premise::new(var(8, "x"), cnf_blob, lrat_blob).is_err());
}

// ---------------------------------------------------------------------------
// Policy comparison
// ---------------------------------------------------------------------------

#[test]
fn equal_budget_rows_expand_equally_when_both_are_incomplete() {
    let premises = premises();
    let goals = goals();
    let probe = find("probe_frontier_8", &goals);
    for budget in [2usize, 4, 8, 16] {
        let goal_size = search(&probe, &premises, Policy::GoalSize, budget);
        let residual = search(&probe, &premises, Policy::Residual, budget);
        assert!(!goal_size.complete);
        assert!(!residual.complete);
        assert_eq!(
            goal_size.expanded, budget,
            "GoalSize should spend the whole budget on this probe"
        );
        assert_eq!(
            residual.expanded, budget,
            "Residual should spend the whole budget on this probe"
        );
        assert_eq!(goal_size.budget, residual.budget);
    }
}

/// A finding of this pilot: on a frontier that holds one immediately closable
/// premise next to a larger open goal, expanding the largest goal first spends
/// the budget without reducing the residual, while the residual policy closes
/// what it can. This is a comparison of two heuristics, not evidence for a
/// learned residual.
#[test]
fn residual_policy_beats_goal_size_on_the_frontier_probe() {
    let premises = premises();
    let goals = goals();
    let frontier = find("probe_frontier_8", &goals);
    for budget in [4usize, 8, 16] {
        let goal_size = search(&frontier, &premises, Policy::GoalSize, budget);
        let residual = search(&frontier, &premises, Policy::Residual, budget);
        assert!(
            (
                residual.residual.holes,
                residual.residual.hole_type_complexity
            ) < (
                goal_size.residual.holes,
                goal_size.residual.hole_type_complexity
            ),
            "probe_frontier_8 budget {budget}: expected Residual to be strictly better, \
             got {:?} vs {:?}",
            residual.residual,
            goal_size.residual
        );
    }

    // The same happens once on the `x = y` probe, but at budget 2 the two
    // policies still coincide; that is recorded, not smoothed over.
    let simple = find("probe_x_eq_y_bv8", &goals);
    let goal_size = search(&simple, &premises, Policy::GoalSize, 4);
    let residual = search(&simple, &premises, Policy::Residual, 4);
    assert_eq!(goal_size.residual.holes, 3);
    assert_eq!(residual.residual.holes, 2);
    let at_two_goal_size = search(&simple, &premises, Policy::GoalSize, 2);
    let at_two_residual = search(&simple, &premises, Policy::Residual, 2);
    assert_eq!(at_two_goal_size.residual, at_two_residual.residual);
}

/// On every goal that is actually reachable within this premise set, the two
/// policies produce identical rows: each frontier there has one hole, so the
/// selection order cannot matter. This is the counterpart of the divergence
/// above and is recorded rather than hidden.
#[test]
fn policies_coincide_on_reachable_goals() {
    let premises = premises();
    let goals = goals();
    for name in reachable_goal_names() {
        let goal = find(name, &goals);
        for budget in 0..=16 {
            let goal_size = search(&goal, &premises, Policy::GoalSize, budget);
            let residual = search(&goal, &premises, Policy::Residual, budget);
            assert_eq!(
                (
                    goal_size.expanded,
                    goal_size.complete,
                    &goal_size.residual,
                    goal_size.verify(&premises),
                ),
                (
                    residual.expanded,
                    residual.complete,
                    &residual.residual,
                    residual.verify(&premises),
                ),
                "{name} budget {budget}: the policies should coincide on a reachable goal"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// R7 proof-term channel
// ---------------------------------------------------------------------------

#[test]
fn channel_hole_types_sum_to_holes() {
    let premises = premises();
    let goals = goals();
    for (name, goal) in &goals {
        for policy in POLICIES {
            for budget in [0usize, 1, 2, 4, 8, 16] {
                let outcome = search(goal, &premises, policy, budget);
                let sample = outcome.term.channel(&premises);
                let context = format!("{name} {policy:?} budget {budget}");

                assert_eq!(sample.holes, outcome.residual.holes, "{context}");
                assert_eq!(
                    sample.hole_types.values().sum::<usize>(),
                    sample.holes,
                    "{context}: hole-type counts must sum to the hole count"
                );
                if sample.holes == 0 {
                    assert!(sample.hole_types.is_empty(), "{context}");
                } else {
                    // In this fragment every hole goal is a Boolean proposition.
                    assert_eq!(sample.hole_types.get("Bool"), Some(&sample.holes));
                }
                assert_eq!(sample.proof_term_size, outcome.term.size(), "{context}");
                assert_eq!(
                    sample.failure_pairs,
                    outcome.residual.failure_pairs.len(),
                    "{context}"
                );
                assert_eq!(
                    sample.certificate_progress,
                    (outcome.term.size() - sample.holes, outcome.term.size()),
                    "{context}"
                );
            }
        }
    }
}

/// Replacing one hole with a `trans` node adds one rule node and two hole
/// children, so the derivation grows by exactly two nodes and the hole count by
/// one. A `sym` expansion adds exactly one node; a leaf rule adds none.
#[test]
fn channel_proof_term_size_grows_by_the_trans_split() {
    let premises = premises();
    let goals = goals();
    let probe = find("probe_x_eq_y_bv8", &goals);

    let mut run = Search::new(&probe, &premises, Policy::GoalSize, 2).record_channels(true);
    let outcome = run.run();
    let series = run.channel_series();
    assert_eq!(series.len(), outcome.expanded + 1);
    assert_eq!(series.len(), 3);

    // Sample 0 is the single root hole.
    assert_eq!(series[0].holes, 1);
    assert_eq!(series[0].proof_term_size, 1);

    // Expansion 1 is `sym`: one rule node and one hole replace one hole.
    assert_eq!(series[1].holes, 1);
    assert_eq!(
        series[1].proof_term_size - series[0].proof_term_size,
        1,
        "a one-premise rule adds exactly one node"
    );

    // Expansion 2 is the `trans` split: one rule node plus two holes replace one
    // hole, so the term grows by exactly two nodes and one extra hole.
    assert_eq!(series[2].holes, 2);
    assert_eq!(
        series[2].proof_term_size - series[1].proof_term_size,
        2,
        "a trans split adds exactly the rule node and its two children"
    );
}

#[test]
fn certificate_progress_is_one_only_for_a_complete_derivation() {
    let premises = premises();
    let goals = goals();
    let mut complete_seen = 0usize;
    for (name, goal) in &goals {
        for policy in POLICIES {
            for budget in [0usize, 1, 2, 4, 8, 16] {
                let outcome = search(goal, &premises, policy, budget);
                let sample = outcome.term.channel(&premises);
                let context = format!("{name} {policy:?} budget {budget}");
                if outcome.complete {
                    complete_seen += 1;
                    assert_eq!(sample.progress, 1.0, "{context}");
                    assert_eq!(
                        sample.certificate_progress,
                        (sample.proof_term_size, sample.proof_term_size),
                        "{context}"
                    );
                } else {
                    assert!(
                        sample.progress < 1.0,
                        "{context}: a partial derivation must be below 1.0, got {}",
                        sample.progress
                    );
                    assert!(
                        sample.certificate_progress.0 < sample.certificate_progress.1,
                        "{context}"
                    );
                }
            }
        }
    }
    assert!(
        complete_seen > 0,
        "the sweep must include complete derivations"
    );
}

#[test]
fn channel_series_length_is_expansions_plus_one() {
    let premises = premises();
    let goals = goals();
    for (name, goal) in &goals {
        for policy in POLICIES {
            for budget in [0usize, 1, 2, 4, 8, 16] {
                let context = format!("{name} {policy:?} budget {budget}");

                let mut run = Search::new(goal, &premises, policy, budget).record_channels(true);
                let outcome = run.run();
                let series = run.channel_series();
                assert_eq!(
                    series.len(),
                    outcome.expanded + 1,
                    "{context}: sample 0 plus one sample per expansion"
                );
                assert_eq!(
                    series.last(),
                    Some(&outcome.term.channel(&premises)),
                    "{context}: the last sample must describe the final term"
                );

                // Recording is off by default, and off means an empty series.
                let mut off = Search::new(goal, &premises, policy, budget);
                let outcome_off = off.run();
                assert!(off.channel_series().is_empty(), "{context}");
                assert_eq!(outcome, outcome_off, "{context}");
            }
        }
    }
}

/// The channel is a read-out, not a change to the search: turning the toggle on
/// must leave the term, residual, expansion count and table row untouched.
#[test]
fn channel_recording_does_not_change_the_search() {
    let premises = premises();
    let goals = goals();
    for (name, goal) in &goals {
        for policy in POLICIES {
            for budget in [0usize, 1, 2, 4, 8, 16] {
                let mut recorded =
                    Search::new(goal, &premises, policy, budget).record_channels(true);
                let with_channel = recorded.run();
                let without_channel = search(goal, &premises, policy, budget);
                assert_eq!(with_channel, without_channel, "{name} {policy:?} {budget}");
                assert_eq!(
                    recorded.channel_series().len(),
                    with_channel.expanded + 1,
                    "{name} {policy:?} {budget}"
                );
            }
        }
    }
}

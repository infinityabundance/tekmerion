//! N1 pilot driver: proof-term residuals over Tekmerion's own native calculus.
//!
//! Runs the two hole-selection policies at equal budget on the native fixture
//! identities, on congruence/symmetry goals built around them, and on two probes
//! that are not reachable within this premise set. Prints one machine-parseable
//! row per `(policy, goal, budget)`.
//!
//! `checker_accept` is the answer of the real `native::check` on the converted
//! certificate. It is `false` for every partial derivation: a derivation with
//! holes is never a proof claim, and no certificate is even built for it.
//!
//! Lines beginning with `#` are comments; the table itself is whitespace
//! separated in the order of [`TABLE_HEADER`].
//!
//! With `--channel`, a second block is appended: the R7 proof-term channel for
//! one goal, one sample per expansion, under both policies. The default output
//! is unchanged when the flag is absent.

use std::collections::BTreeMap;
use std::process::ExitCode;

use tekmerion::native::{Certificate, Term};
use tekmerion::tools::holes::{
    premises_from_certificates, search, Policy, Premise, Search, TABLE_HEADER,
};

const ADD_COMM_CERT: &str = include_str!("../../tests/fixtures/native/add_comm_8.cert");
const SUB_ADD_CERT: &str = include_str!("../../tests/fixtures/native/sub_add_64.cert");

const BUDGETS: &[usize] = &[0, 1, 2, 4, 8, 16];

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

fn goals(add_comm: Term, sub_add: Term) -> Vec<(&'static str, Term)> {
    let x8 = var(8, "x");
    let y8 = var(8, "y");
    let z8 = var(8, "z");
    let w8 = var(8, "w");
    let v8 = var(8, "v");
    let x64 = var(64, "x");
    let y64 = var(64, "y");
    let z64 = var(64, "z");

    // (x + y) gives a congruence position for the 8-bit commutativity premise.
    let congr_add_comm = eq(
        add(add(x8.clone(), y8.clone()), z8.clone()),
        add(add(y8.clone(), x8.clone()), z8.clone()),
    );

    // Congruence on the 64-bit (x + y) - y = x premise, wrapped in one add.
    let dif64 = sub(add(x64.clone(), y64.clone()), y64.clone());
    let congr_sub_add = eq(
        add(dif64.clone(), z64.clone()),
        add(x64.clone(), z64.clone()),
    );

    // The same identity in the other orientation: only `sym` can start it.
    let sym_sub_add = eq(x64.clone(), dif64);

    // Probe 1: semantically false, so it can never be a complete derivation.
    let probe_x_eq_y = eq(x8.clone(), y8.clone());

    // Probe 2: `y + x = (z + w) + v`, also false. It is shaped so that after
    // `sym` and one `trans`, the frontier holds the closable 8-bit premise
    // proposition next to a larger open goal: the two policies must disagree.
    let probe_frontier = eq(add(y8, x8), add(add(z8, w8), v8));

    vec![
        ("add_comm_8", add_comm),
        ("sub_add_64", sub_add),
        ("congr_add_comm_8", congr_add_comm),
        ("congr_sub_add_64", congr_sub_add),
        ("sym_sub_add_64", sym_sub_add),
        ("probe_x_eq_y_bv8", probe_x_eq_y),
        ("probe_frontier_8", probe_frontier),
    ]
}

fn main() -> ExitCode {
    let want_channel = std::env::args().any(|argument| argument == "--channel");
    let add_comm_cert = match Certificate::parse(ADD_COMM_CERT) {
        Ok(cert) => cert,
        Err(error) => {
            eprintln!("native fixture add_comm_8 does not parse: {error}");
            return ExitCode::FAILURE;
        }
    };
    let sub_add_cert = match Certificate::parse(SUB_ADD_CERT) {
        Ok(cert) => cert,
        Err(error) => {
            eprintln!("native fixture sub_add_64 does not parse: {error}");
            return ExitCode::FAILURE;
        }
    };
    let premises: Vec<Premise> = match premises_from_certificates(&[&add_comm_cert, &sub_add_cert])
    {
        Ok(premises) => premises,
        Err(error) => {
            eprintln!("native fixtures do not yield bitblast premises: {error}");
            return ExitCode::FAILURE;
        }
    };

    let add_comm = add_comm_cert
        .step(add_comm_cert.theorem_id())
        .expect("the fixture names its theorem step")
        .conclusion()
        .clone();
    let sub_add = sub_add_cert
        .step(sub_add_cert.theorem_id())
        .expect("the fixture names its theorem step")
        .conclusion()
        .clone();
    let goal_list = goals(add_comm, sub_add);

    println!("# N1 residual pilot: proof-term search with typed holes, native calculus");
    println!("# policy order: GoalSize then Residual, at equal budget");
    for (name, goal) in &goal_list {
        println!("# goal {name}: {}", goal.render());
    }
    println!("# a partial derivation is never a proof claim; checker_accept is false for it");
    println!("{TABLE_HEADER}");

    let largest = *BUDGETS.last().expect("at least one budget");
    let mut details: Vec<String> = Vec::new();
    let mut seen_details: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for (name, goal) in &goal_list {
        for budget in BUDGETS {
            for policy in [Policy::GoalSize, Policy::Residual] {
                let outcome = search(goal, &premises, policy, *budget);
                println!("{}", outcome.table_row(name, &premises));
                if *budget == largest && !outcome.complete {
                    for (hole, premise) in &outcome.residual.failure_pairs {
                        let line = format!(
                            "# {} {} | {} <> {}",
                            policy.name(),
                            name,
                            hole.render(),
                            premise.render()
                        );
                        if seen_details.insert(line.clone()) {
                            details.push(line);
                        }
                    }
                }
            }
        }
    }

    if !details.is_empty() {
        println!("# failure pairs at budget {largest} (hole goal, premise proposition)");
        for line in details {
            println!("{line}");
        }
    }

    if want_channel {
        print_channel(&premises, &goal_list);
    }

    ExitCode::SUCCESS
}

/// The R7 proof-term channel for one goal, one sample per expansion, under both
/// policies. This block is only printed when `--channel` is passed.
fn print_channel(premises: &[Premise], goals: &[(&'static str, Term)]) {
    const CHANNEL_BUDGET: usize = 16;
    const CHANNEL_GOAL: &str = "probe_frontier_8";
    let goal = goals
        .iter()
        .find(|(name, _)| *name == CHANNEL_GOAL)
        .map(|(_, goal)| goal)
        .expect("the channel goal is in the pilot list");

    println!("# R7 proof-term channel: goal {CHANNEL_GOAL}, budget {CHANNEL_BUDGET}");
    println!("# step 0 is the root hole; step k is the state after k expansions");
    for policy in [Policy::GoalSize, Policy::Residual] {
        let mut run = Search::new(goal, premises, policy, CHANNEL_BUDGET).record_channels(true);
        let outcome = run.run();
        println!(
            "# policy {} expanded={} complete={} stuck={}",
            policy.name(),
            outcome.expanded,
            outcome.complete,
            outcome.stuck
        );
        println!("step holes types size progress failures");
        for (step, sample) in run.channel_series().iter().enumerate() {
            println!(
                "{} {} {} {} {:.4} {}",
                step,
                sample.holes,
                render_types(&sample.hole_types),
                sample.proof_term_size,
                sample.progress,
                sample.failure_pairs
            );
        }
    }
}

fn render_types(types: &BTreeMap<String, usize>) -> String {
    if types.is_empty() {
        return "-".to_string();
    }
    types
        .iter()
        .map(|(name, count)| format!("{name}:{count}"))
        .collect::<Vec<_>>()
        .join(",")
}

//! N2 pilot driver: CEGIS for helper lemmas over Tekmerion's own calculus.
//!
//! Builds three provable goals plus one that reuses a second lemma, seeds two
//! helper lemmas, and runs [`tekmerion::tools::cegis::run`]. Two of the goals are
//! congruence consequences of the *same* seed lemma, so reuse is measured
//! structurally rather than assumed.
//!
//! Output (whitespace separated):
//!
//! ```text
//! goal proved lemmas_used certificate_digest checker_accept
//! <one row per goal>
//! reuse lemma times_used goals
//! <one row per lemma>
//! ```
//!
//! Lines beginning with `#` are comments. If `cadical` cannot be executed the
//! binary prints the exact error and exits non-zero; it never skips silently.

use std::process::ExitCode;

use tekmerion::native::Term;
use tekmerion::tools::cegis::{resolve_cadical, run, Goal, Lemma};

const BUDGET: usize = 64;

fn var(width: u32, name: &str) -> Term {
    Term::var(width, name).expect("canonical variable name")
}

fn add(left: Term, right: Term) -> Term {
    Term::add(left, right).expect("equal widths")
}

fn eq(left: Term, right: Term) -> Term {
    Term::eq(left, right).expect("equal widths")
}

fn seeds() -> Vec<Lemma> {
    let x = var(8, "x");
    let y = var(8, "y");
    let p = var(8, "p");
    let q = var(8, "q");
    vec![
        // The shared helper.
        Lemma::new(
            "comm8",
            eq(add(x.clone(), y.clone()), add(y.clone(), x.clone())),
        ),
        // A structurally identical helper with different variables, used once.
        Lemma::new(
            "comm8_alt",
            eq(add(p.clone(), q.clone()), add(q.clone(), p.clone())),
        ),
    ]
}

fn goals() -> Vec<Goal> {
    let x = var(8, "x");
    let y = var(8, "y");
    let z = var(8, "z");
    let p = var(8, "p");
    let q = var(8, "q");
    let r = var(8, "r");

    // Congruence on the left operand: (x + y) + z = (y + x) + z, from comm8.
    let congr_left = eq(
        add(add(x.clone(), y.clone()), z.clone()),
        add(add(y.clone(), x.clone()), z.clone()),
    );
    // Congruence on the right operand: z + (x + y) = z + (y + x), from comm8.
    let congr_right = eq(
        add(z.clone(), add(x.clone(), y.clone())),
        add(z.clone(), add(y.clone(), x.clone())),
    );
    // Associativity: proved directly, no helper lemma is in its derivation.
    let assoc = eq(add(add(x.clone(), y.clone()), z.clone()), add(x, add(y, z)));
    // Congruence from the once-used helper comm8_alt.
    let alt = eq(
        add(add(p.clone(), q.clone()), r.clone()),
        add(add(q.clone(), p.clone()), r.clone()),
    );

    vec![
        Goal::new("congr_left", congr_left),
        Goal::new("congr_right", congr_right),
        Goal::new("assoc", assoc),
        Goal::new("alt_once", alt),
    ]
}

fn main() -> ExitCode {
    match resolve_cadical() {
        Ok(path) => println!("# cadical: {path}"),
        Err(error) => {
            eprintln!("cegis: {error}");
            return ExitCode::FAILURE;
        }
    }

    let report = run(&goals(), &seeds(), BUDGET);
    if let Some(error) = &report.error {
        eprintln!("cegis: {error}");
        return ExitCode::FAILURE;
    }

    println!("# N2 CEGIS pilot: counterexample -> generalised lemma -> kernel proof");
    println!("# reuse is measured structurally over each goal derivation's strict premise closure");
    println!("goal proved lemmas_used certificate_digest checker_accept");
    for goal in &report.goals {
        let lemmas_used = if goal.lemmas_used.is_empty() {
            "-".to_string()
        } else {
            goal.lemmas_used.join(",")
        };
        let digest = goal
            .certificate_digest
            .map(|digest| digest.hex())
            .unwrap_or_else(|| "-".to_string());
        println!(
            "{} {} {} {} {}",
            goal.name, goal.proved, lemmas_used, digest, goal.checker_accept
        );
    }

    println!("reuse lemma times_used goals");
    for lemma in &report.lemmas {
        let goals_using = if lemma.goals_using.is_empty() {
            "-".to_string()
        } else {
            lemma.goals_using.join(",")
        };
        println!("reuse {} {} {}", lemma.name, lemma.times_used, goals_using);
    }

    println!(
        "# solver_calls={} budget={} exhausted={} reused={}",
        report.solver_calls,
        report.budget,
        report.exhausted,
        report.reused().len()
    );

    ExitCode::SUCCESS
}

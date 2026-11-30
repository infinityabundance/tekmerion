//! N2 CEGIS conformance: the counterexample/certification loop, generalisation
//! soundness, kernel acceptance, and structural lemma reuse.
//!
//! Every "proved" claim in these tests is backed by a call to the real
//! `native::check`; no count is trusted without the checker.

use tekmerion::native::{bitblast, check, Term};
use tekmerion::tools::cegis::{
    certify, certify_result, counterexample, generalise, generalise_detailed, run,
    verify_generalisation, GeneraliseRule, Goal, Lemma, Model,
};
use tekmerion::Digest;

fn var(width: u32, name: &str) -> Term {
    Term::var(width, name).expect("canonical variable name")
}

fn add(left: Term, right: Term) -> Term {
    Term::add(left, right).expect("equal widths")
}

fn eq(left: Term, right: Term) -> Term {
    Term::eq(left, right).expect("equal widths")
}

fn constant(width: u32, value: u64) -> Term {
    Term::constant(width, value).expect("literal fits its width")
}

/// The 8-bit commutativity identity `x + y = y + x`.
fn add_comm_8() -> Term {
    let x = var(8, "x");
    let y = var(8, "y");
    eq(add(x.clone(), y.clone()), add(y, x))
}

/// A deliberately false lemma: `x + 3 = x` is false for every `x`.
/// It carries one constant and one compound subterm, so both generalisation
/// rules have something to abstract.
fn false_lemma() -> Term {
    let x = var(8, "x");
    eq(add(x.clone(), constant(8, 3)), x)
}

fn seeds() -> Vec<Lemma> {
    let x = var(8, "x");
    let y = var(8, "y");
    let p = var(8, "p");
    let q = var(8, "q");
    vec![
        Lemma::new("comm8", eq(add(x.clone(), y.clone()), add(y, x))),
        Lemma::new("comm8_alt", eq(add(p.clone(), q.clone()), add(q, p))),
    ]
}

fn goals() -> Vec<Goal> {
    let x = var(8, "x");
    let y = var(8, "y");
    let z = var(8, "z");
    let p = var(8, "p");
    let q = var(8, "q");
    let r = var(8, "r");
    vec![
        Goal::new(
            "congr_left",
            eq(
                add(add(x.clone(), y.clone()), z.clone()),
                add(add(y.clone(), x.clone()), z.clone()),
            ),
        ),
        Goal::new(
            "congr_right",
            eq(
                add(z.clone(), add(x.clone(), y.clone())),
                add(z.clone(), add(y.clone(), x.clone())),
            ),
        ),
        Goal::new(
            "assoc",
            eq(add(add(x.clone(), y.clone()), z.clone()), add(x, add(y, z))),
        ),
        Goal::new(
            "alt_once",
            eq(
                add(add(p.clone(), q.clone()), r.clone()),
                add(add(q.clone(), p.clone()), r),
            ),
        ),
    ]
}

#[test]
fn no_counterexample_implies_a_certificate_the_checker_accepts() {
    let prop = add_comm_8();
    assert!(
        counterexample(&prop).is_none(),
        "a valid proposition has no counterexample"
    );
    let certificate = certify(&prop).expect("a valid proposition is certifiable");
    let theorem = check(&certificate).expect("native::check accepts the certificate");
    assert_eq!(theorem.proposition(), &prop);
}

#[test]
fn accepted_certificate_is_bound_to_the_lemmas_proposition() {
    let prop = add_comm_8();
    let other = false_lemma();
    let certificate = certify(&prop).expect("valid proposition is certifiable");
    let theorem = check(&certificate).expect("native::check accepts");
    assert_eq!(
        theorem.proposition(),
        &prop,
        "the certificate binds the lemma"
    );
    assert_ne!(theorem.proposition(), &other);
    let root = certificate
        .step(certificate.theorem_id())
        .expect("the theorem step exists");
    assert_eq!(root.conclusion(), &prop);
}

#[test]
fn a_false_lemma_has_a_counterexample_and_is_never_certified() {
    let fals = false_lemma();
    let model = counterexample(&fals).expect("a false proposition has a counterexample");
    assert_eq!(model.proposition_digest, fals.digest());
    assert!(
        certify(&fals).is_none(),
        "a false lemma must never be certified"
    );
    let outcome = certify_result(&fals).expect("the solver runs");
    assert!(outcome.certificate.is_none());
    let refusal = outcome.refusal.expect("a refusal is recorded");
    assert!(
        refusal.contains("SAT") || refusal.contains("not valid"),
        "the refusal names the reason: {refusal}"
    );

    // Every generalisation is either provable (and then its statement is the
    // generalisation, never the false original) or dropped.
    let generalisations = generalise_detailed(&fals);
    assert!(!generalisations.is_empty(), "the false lemma generalises");
    for candidate in &generalisations {
        assert!(
            verify_generalisation(candidate, &fals),
            "a generalisation recovers the original when instantiated"
        );
        assert_ne!(&candidate.proposition, &fals);
        if let Some(certificate) = certify(&candidate.proposition) {
            let theorem = check(&certificate).expect("the checker accepts it");
            assert_eq!(theorem.proposition(), &candidate.proposition);
            assert_ne!(
                theorem.proposition(),
                &fals,
                "the false original is never the accepted statement"
            );
        }
    }
}

#[test]
fn generalise_returns_only_verified_weaker_propositions() {
    let fals = false_lemma();
    let model = counterexample(&fals).expect("counterexample");

    let detailed = generalise_detailed(&fals);
    assert!(!detailed.is_empty());
    for candidate in &detailed {
        assert!(
            verify_generalisation(candidate, &fals),
            "checked, not assumed: {} is an instance relation",
            candidate.proposition.render()
        );
    }

    let required = generalise(&fals, &model);
    assert_eq!(
        required.len(),
        detailed.len(),
        "the required entry point returns the same candidates"
    );
    for (proposition, candidate) in required.iter().zip(detailed.iter()) {
        assert_eq!(proposition, &candidate.proposition);
        assert!(verify_generalisation(candidate, &fals));
    }
}

#[test]
fn generalise_exposes_at_least_two_rules() {
    let fals = false_lemma();
    let detailed = generalise_detailed(&fals);
    let has_constant = detailed
        .iter()
        .any(|candidate| candidate.rule == GeneraliseRule::ConstantToVariable);
    let has_subterm = detailed
        .iter()
        .any(|candidate| candidate.rule == GeneraliseRule::SubtermToVariable);
    assert!(has_constant, "the constant rule fires");
    assert!(has_subterm, "the compound-subterm rule fires");
}

#[test]
fn generalise_refuses_a_model_bound_to_another_proposition() {
    let prop = add_comm_8();
    let wrong = Model {
        proposition_digest: Digest::of_label("some other proposition"),
        dimacs_digest: bitblast(&prop).expect("bitblast").digest(),
        literals: Vec::new(),
    };
    assert!(
        generalise(&prop, &wrong).is_empty(),
        "a model for a different proposition cannot justify a generalisation"
    );
}

fn shared_run() -> tekmerion::tools::cegis::Report {
    run(&goals(), &seeds(), 64)
}

fn goal<'a>(
    report: &'a tekmerion::tools::cegis::Report,
    name: &str,
) -> &'a tekmerion::tools::cegis::GoalReport {
    report
        .goals
        .iter()
        .find(|goal| goal.name == name)
        .unwrap_or_else(|| panic!("goal {name} is in the report"))
}

fn lemma<'a>(
    report: &'a tekmerion::tools::cegis::Report,
    name: &str,
) -> &'a tekmerion::tools::cegis::LemmaReport {
    report
        .lemmas
        .iter()
        .find(|lemma| lemma.name == name)
        .unwrap_or_else(|| panic!("lemma {name} is in the report"))
}

#[test]
fn a_shared_lemma_is_reused_by_two_goals() {
    let report = shared_run();
    assert!(report.error.is_none());
    assert!(!report.exhausted);
    let shared = lemma(&report, "comm8");
    assert!(shared.proved, "the shared lemma is proved");
    assert_eq!(
        shared.times_used, 2,
        "two different goal derivations use it"
    );
    assert!(shared.goals_using.contains(&"congr_left".to_string()));
    assert!(shared.goals_using.contains(&"congr_right".to_string()));
    assert!(report.reused().iter().any(|lemma| lemma.name == "comm8"));
}

#[test]
fn a_lemma_used_once_is_not_reused() {
    let report = shared_run();
    let once = lemma(&report, "comm8_alt");
    assert!(once.proved);
    assert_eq!(once.times_used, 1, "used by exactly one goal");
    assert!(!once.reused());
    assert!(report
        .reused()
        .iter()
        .all(|lemma| lemma.name != "comm8_alt"));
}

#[test]
fn a_direct_goal_derivation_uses_no_lemma() {
    let report = shared_run();
    let direct = goal(&report, "assoc");
    assert!(direct.proved);
    assert!(direct.checker_accept);
    assert!(
        direct.lemmas_used.is_empty(),
        "a direct proof has no lemma in its strict premise closure"
    );
    let congr = goal(&report, "congr_left");
    assert!(congr.proved);
    assert_eq!(congr.lemmas_used, vec!["comm8".to_string()]);
}

#[test]
fn two_runs_produce_identical_reports() {
    let first = shared_run();
    let second = shared_run();
    assert_eq!(first, second, "the loop is deterministic");
}

#[test]
fn budget_exhaustion_is_reported_not_hidden() {
    let zero = run(&goals(), &seeds(), 0);
    assert!(zero.exhausted, "a zero budget is exhausted");
    assert_eq!(zero.solver_calls, 0);
    for goal in &zero.goals {
        assert!(!goal.proved);
        assert!(goal.note.as_deref().unwrap_or_default().contains("budget"));
    }

    let one = run(&goals(), &seeds(), 1);
    assert!(one.exhausted, "a one-call budget runs out");
    assert_eq!(one.solver_calls, 1);
    assert!(one.error.is_none(), "exhaustion is not an error");
    assert!(one.goals.iter().all(|goal| !goal.proved));
}

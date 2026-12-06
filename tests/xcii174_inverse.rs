//! T11.38.1–T11.38.3, T11.38.6 — the inverse telescoper.
//!
//! These tests exercise the Rust surface only.  A `Candidate` is a proposal; no
//! kernel run is performed here and none is claimed.

use std::collections::BTreeMap;

use tekmerion::tools::arith_derive::{
    defect, literal_difference, AdmissibleBasis, ArithmeticRelation, Base, BasePoly, BasisElement,
    DiscoveryOutcome, ExactInverseTelescoper, InverseRefusal, InverseTelescoper, LinearEquation,
    LocalEquation, Quantity, SearchBudget, SemanticTransition, StateExpression,
};
use tekmerion::tools::residual::DependencyRole;

/// The positional exponent of the terminal carry: a two-limb addition, `B^2`.
const K: usize = 2;

fn q(name: &str) -> Quantity {
    Quantity::value(name)
}

fn single(name: &str, coefficient: BasePoly) -> LinearEquation {
    let mut equation = LinearEquation::zero();
    equation.add_term(q(name), coefficient);
    equation
}

fn render(equation: &LinearEquation) -> String {
    equation
        .terms()
        .iter()
        .map(|(quantity, coefficient)| {
            format!(
                "({})*{}",
                coefficient.render(Base::Symbol),
                quantity.render()
            )
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

/// The decoded aggregate addition step, `Z + B^K*c_k = X + Y`, with the output
/// `Z` in the post-state.  `c_k` is the terminal carry: a free channel the
/// transition does not determine.
fn carry_transition() -> SemanticTransition {
    let mut relation = LinearEquation::zero();
    relation.add_term(q("Z@1"), BasePoly::constant(1));
    relation.add_term(q("c_k"), BasePoly::base_pow(K));
    relation.add_term(q("X@0"), BasePoly::constant(-1));
    relation.add_term(q("Y@0"), BasePoly::constant(-1));
    SemanticTransition::new(relation, vec![q("Z@1")])
        .expect("the output Z@1 has a unit coefficient")
}

/// The naive conservation `F = X + Y - Z`: `X`, `Y` are the pre-state inputs and
/// `Z` is the post-state output.
fn naive_carry_target() -> LinearEquation {
    let mut equation = LinearEquation::zero();
    equation.add_term(q("X@0"), BasePoly::constant(1));
    equation.add_term(q("Y@0"), BasePoly::constant(1));
    equation.add_term(q("Z@1"), BasePoly::constant(-1));
    equation
}

/// The basis offers the terminal-carry variable itself, with unit coefficient.
/// It does *not* offer the weighted potential `B^K*c_k`.
fn carry_basis() -> AdmissibleBasis {
    AdmissibleBasis::new(vec![BasisElement::semantic(
        "terminal carry",
        single("c_k", BasePoly::constant(1)),
    )])
}

// T11.38.1 / T11.38.2: from the naive `F = X + Y - Z` and the decoded step
// equation, the solver discovers `G = B^K*c_k`, forms `I = F - G`, and certifies
// `D_T I = 0`.  The weighted potential was not supplied.
#[test]
fn the_carry_potential_is_discovered_by_inversion() {
    let transition = carry_transition();
    let target_form = naive_carry_target();
    let target = ArithmeticRelation::target_only(target_form.clone());
    let basis = carry_basis();
    let budget = SearchBudget::unlimited();

    // The operator: D_T F = B^K*c_k, the terminal-carry residual.
    let f = StateExpression::new(target_form.clone());
    let residual = defect(&transition, &f).expect("the transition admits the defect");
    assert_eq!(
        residual.relation().coefficient(&q("c_k")),
        Some(&BasePoly::base_pow(K)),
        "D_T F is the weighted terminal carry"
    );
    assert_eq!(
        residual.relation().terms().len(),
        1,
        "no other quantity survives the reduction"
    );
    println!("D_T F = `{}`", residual.render(Base::Symbol));

    // The literal difference reuses `transition_difference` and retains both
    // state versions before reduction.
    assert!(literal_difference(&transition, &f).retains_state_versions());

    let tool = ExactInverseTelescoper::new();
    let outcome = tool.discover(&transition, &target, &basis, &budget);
    let potential = match outcome {
        DiscoveryOutcome::Candidate { potential, .. } => potential,
        other => panic!("expected a candidate, got {other:?}"),
    };

    // The solver supplied the positional weight; the basis did not.
    assert_eq!(
        basis.elements()[0]
            .generator
            .relation()
            .coefficient(&q("c_k")),
        Some(&BasePoly::constant(1)),
        "the basis supplies c_k with unit coefficient"
    );
    assert_eq!(
        potential.relation().coefficient(&q("c_k")),
        Some(&BasePoly::base_pow(K)),
        "the discovered G is B^K*c_k"
    );
    assert!(
        !basis.elements().iter().any(
            |element| element.generator.relation().coefficient(&q("c_k"))
                == Some(&BasePoly::base_pow(K))
        ),
        "the weighted potential B^K*c_k was not supplied"
    );
    println!("discovered G = `{}`", render(potential.relation()));

    // I = F - G and D_T I = 0, with a certificate that replays.
    let invariant = target_form.add(&potential.relation().scale(&BasePoly::constant(-1)));
    println!("I = `{}`", render(&invariant));
    let recomputed = defect(&transition, &StateExpression::new(invariant.clone()))
        .expect("the defect of I is computable");
    assert!(
        recomputed.is_zero(),
        "D_T I = 0, got `{}`",
        recomputed.render(Base::Symbol)
    );

    let certificate = tool
        .certify(&transition, &target, &basis, &budget)
        .expect("the correction certifies");
    assert_eq!(certificate.invariant, invariant);
    assert!(
        certificate.residual.is_zero(),
        "the certificate records D_T I = 0"
    );
    certificate
        .check(&transition, &basis)
        .expect("the certificate replays from its own data");
}

// T11.38.3: a residual outside the supplied basis is an obstruction about the
// basis, never a candidate and never an impossibility.
#[test]
fn a_residual_outside_the_basis_is_an_obstruction_not_an_impossibility() {
    let transition = carry_transition();
    let target = ArithmeticRelation::target_only(naive_carry_target());
    let basis = AdmissibleBasis::new(vec![BasisElement::semantic(
        "unrelated free word",
        single("w", BasePoly::constant(1)),
    )]);
    let tool = ExactInverseTelescoper::new();
    let outcome = tool.discover(&transition, &target, &basis, &SearchBudget::unlimited());

    match outcome {
        DiscoveryOutcome::Obstruction { residual, missing } => {
            assert_eq!(
                residual.relation().coefficient(&q("c_k")),
                Some(&BasePoly::base_pow(K)),
                "the obstruction names the residual B^K*c_k"
            );
            assert!(
                missing
                    .iter()
                    .any(|dependency| dependency.symbol.name == "c_k"
                        && dependency.role == DependencyRole::Unaccounted),
                "the missing terminal carry is named: {missing:?}"
            );
            println!("obstruction: {}", residual.render(Base::Symbol));
        }
        other => panic!("a residual outside the basis is an obstruction, not {other:?}"),
    }
}

// T11.38.2 non-vacuity: `G = F` would give `I = 0`, so it is refused.
#[test]
fn a_correction_equal_to_the_invariant_is_rejected() {
    let transition = carry_transition();
    let target_form = naive_carry_target();
    let target = ArithmeticRelation::target_only(target_form.clone());
    // The adversarial basis supplies the target itself; its reduced defect is
    // exactly the whole residual, so the solver would return G = F.
    let basis = AdmissibleBasis::new(vec![BasisElement::semantic(
        "the target itself",
        target_form,
    )]);
    let tool = ExactInverseTelescoper::new();

    assert_eq!(
        tool.discover_detailed(&transition, &target, &basis, &SearchBudget::unlimited()),
        Err(InverseRefusal::VacuousCorrection),
        "G = F is vacuous"
    );
    assert_eq!(
        tool.discover(&transition, &target, &basis, &SearchBudget::unlimited()),
        DiscoveryOutcome::Unsupported,
        "the trait surface rejects the vacuous correction"
    );
}

// T11.38.2 non-vacuity: an unconstrained variable that merely encodes the
// residual is refused, and so is a correction flagged as not contributing.
#[test]
fn an_unconstrained_correction_variable_is_rejected() {
    let transition = carry_transition();
    let target = ArithmeticRelation::target_only(naive_carry_target());
    let tool = ExactInverseTelescoper::new();

    let unconstrained = AdmissibleBasis::new(vec![BasisElement::unconstrained(
        "free residual variable",
        single("c_k", BasePoly::constant(1)),
    )]);
    assert_eq!(
        tool.discover_detailed(
            &transition,
            &target,
            &unconstrained,
            &SearchBudget::unlimited()
        ),
        Err(InverseRefusal::UnconstrainedVariable {
            label: "free residual variable".to_string()
        })
    );
    assert_eq!(
        tool.discover(
            &transition,
            &target,
            &unconstrained,
            &SearchBudget::unlimited()
        ),
        DiscoveryOutcome::Unsupported
    );

    let non_contributing = AdmissibleBasis::new(vec![BasisElement::non_contributing(
        "unrelated to the specification",
        single("c_k", BasePoly::constant(1)),
    )]);
    assert_eq!(
        tool.discover_detailed(
            &transition,
            &target,
            &non_contributing,
            &SearchBudget::unlimited()
        ),
        Err(InverseRefusal::NonContributingCorrection {
            label: "unrelated to the specification".to_string()
        })
    );
}

// T11.38.3 / T11.38.6: budget exhaustion is a distinct outcome from an
// unsupported input.
#[test]
fn a_budget_exhaustion_is_distinct_from_unsupported() {
    let transition = carry_transition();
    let target = ArithmeticRelation::target_only(naive_carry_target());
    let tool = ExactInverseTelescoper::new();

    let exhausted = tool.discover(&transition, &target, &carry_basis(), &SearchBudget::new(0));
    assert_eq!(exhausted, DiscoveryOutcome::BudgetExhausted);

    let unconstrained = AdmissibleBasis::new(vec![BasisElement::unconstrained(
        "free residual variable",
        single("c_k", BasePoly::constant(1)),
    )]);
    let unsupported = tool.discover(
        &transition,
        &target,
        &unconstrained,
        &SearchBudget::unlimited(),
    );
    assert_eq!(unsupported, DiscoveryOutcome::Unsupported);
    assert_ne!(
        exhausted, unsupported,
        "budget exhaustion is not unsupported"
    );
}

// T11.38.3: solve `Q = Σ_i λ_i E_i` with exact coefficients and check the
// result by replay.
#[test]
fn the_decomposition_coefficients_solve_the_target() {
    // E0 = a + c, E1 = b + c.  With λ = (3, -B) the combination is
    // 3*a - B*b + (3-B)*c, which is the target Q.
    let mut e0 = LinearEquation::zero();
    e0.add_term(q("a"), BasePoly::constant(1));
    e0.add_term(q("c"), BasePoly::constant(1));
    let mut e1 = LinearEquation::zero();
    e1.add_term(q("b"), BasePoly::constant(1));
    e1.add_term(q("c"), BasePoly::constant(1));

    let mut target_form = LinearEquation::zero();
    target_form.add_term(q("a"), BasePoly::constant(3));
    target_form.add_term(q("b"), BasePoly::base_pow(1).neg());
    target_form.add_term(
        q("c"),
        BasePoly::constant(3).add(&BasePoly::base_pow(1).neg()),
    );

    let target = ArithmeticRelation::new(
        target_form.clone(),
        vec![LocalEquation::new("E0", e0), LocalEquation::new("E1", e1)],
    );
    // The target is unversioned, so its literal difference vanishes; this run is
    // about the decomposition.
    let transition = carry_transition();
    let tool = ExactInverseTelescoper::new();
    let outcome = tool.discover(
        &transition,
        &target,
        &AdmissibleBasis::empty(),
        &SearchBudget::unlimited(),
    );
    let decomposition = match outcome {
        DiscoveryOutcome::Candidate { decomposition, .. } => decomposition,
        other => panic!("expected a decomposition candidate, got {other:?}"),
    };

    let mut replay = LinearEquation::zero();
    for item in &decomposition {
        replay = replay.add(&item.equation.scale(&item.coefficient));
    }
    assert!(
        replay.same_as(&target_form),
        "Q = Σ λ_i E_i by replay: {} vs {}",
        render(&replay),
        render(&target_form)
    );

    let coefficients: BTreeMap<&str, &BasePoly> = decomposition
        .iter()
        .map(|item| (item.label.as_str(), &item.coefficient))
        .collect();
    assert_eq!(
        coefficients.get("E0"),
        Some(&&BasePoly::constant(3)),
        "λ_0 = 3"
    );
    assert_eq!(
        coefficients.get("E1"),
        Some(&&BasePoly::base_pow(1).neg()),
        "λ_1 = -B"
    );
    println!(
        "decomposition: {}",
        decomposition
            .iter()
            .map(|item| format!("{}*{}", item.coefficient.render(Base::Symbol), item.label))
            .collect::<Vec<_>>()
            .join(" + ")
    );
}

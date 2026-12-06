//! T11.39.1–T11.39.3, T11.39.5 — monomial keys, the exponential ghost, the
//! difference frame, and the real `madd` discovery run.
//!
//! These tests run the **real** decoded ARM `bignum_madd` chain.  The expected
//! outcome (`W' = B*W`, `Z' = Z + W*zn - W*zo`, `S' = S + W*P`,
//! `zn + B*C' = C + zo + P`, `D_T F = W*C - B*W*C'`, `G = -W*C`,
//! `I = Z + W*C - S`, `D_T I = W*(pass) = 0`) is produced by the engine, not
//! asserted into it: the tests print what the solver returns and check the
//! invariants that must hold if the derivation is real.

use std::collections::BTreeMap;

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, discover_madd_correction, sum_over_bound, Arch, Base, BasePoly,
    BodyComposition, DiscoveryBranch, DiscoveryOutcome, ExponentialGhost, FrameDifference,
    LinearEquation, LoopBound, Monomial, OuterLoopContract, Quantity, SearchBudget, Summation,
    SymbolicWeight,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;

/// The real decoded ARM `bignum_madd` (s2n-bignum, `arm/generic/bignum_madd.S`).
fn madd_slice() -> Vec<Step> {
    let text = "\
0000000000000000 <bignum_madd>:\n\
   0: cbz x0, 0x90 <Lbignum_madd_end>\n\
   4: mov x6, xzr\n\
   8: mov x7, xzr\n\
   c: mov x9, xzr\n\
  10: ldr x8, [x1, x9, lsl #3]\n\
  14: adds x6, x6, x8\n\
  18: adcs x7, x7, xzr\n\
  1c: adc x8, xzr, xzr\n\
  20: add x11, x9, #0x1\n\
  24: cmp x11, x2\n\
  28: csel x12, x11, x2, lo\n\
  2c: subs x11, x11, x4\n\
  30: csel x11, x11, xzr, hs\n\
  34: subs x10, x12, x11\n\
  38: b.ls 0x74 <Lbignum_madd_innerend>\n\
  3c: lsl x14, x11, #3\n\
  40: add x14, x14, x3\n\
  44: sub x15, x9, x12\n\
  48: lsl x15, x15, #3\n\
  4c: add x15, x15, x5\n\
  50: ldr x11, [x14], #0x8\n\
  54: ldr x12, [x15, x10, lsl #3]\n\
  58: mul x13, x11, x12\n\
  5c: umulh x11, x11, x12\n\
  60: adds x6, x6, x13\n\
  64: adcs x7, x7, x11\n\
  68: adc x8, x8, xzr\n\
  6c: subs x10, x10, #0x1\n\
  70: b.ne 0x50 <Lbignum_madd_innerloop>\n\
  74: str x6, [x1, x9, lsl #3]\n\
  78: mov x6, x7\n\
  7c: mov x7, x8\n\
  80: add x9, x9, #0x1\n\
  84: cmp x9, x0\n\
  88: b.lo 0x10 <Lbignum_madd_outerloop>\n\
  8c: mov x0, x6\n\
  90: ret\n";
    parse_disassembly(text)
}

fn decoded_chain() -> (Summation, tekmerion::tools::arith_derive::OuterComposition) {
    let steps = madd_slice();
    let inner: Vec<Step> = steps
        .iter()
        .filter(|step| (0x50..0x6c).contains(&step.address))
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => panic!("the madd inner body must compose: {missing}"),
    };
    let bound = LoopBound::from_decoded(&steps, "arm", "x10", "N")
        .expect("the decoded inner counter bounds the inner loop");
    let summation = sum_over_bound(&composed.relation, &bound).expect("the inner recurrence sums");
    let contract = OuterLoopContract::from_decoded(&steps, "arm", "x9", "x10", "P", "N")
        .expect("the outer contract is decoded from the CFG");
    let outer = compose_outer(&summation, &contract).expect("the inner summary composes");
    (summation, outer)
}

fn q(name: &str) -> Quantity {
    Quantity::value(name)
}

fn order_of(relation: &LinearEquation) -> Vec<Monomial> {
    relation
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.clone())
        .collect()
}

fn render(relation: &LinearEquation) -> String {
    relation.render_monomials_with(Base::Symbol, &order_of(relation))
}

// T11.39.2: substituting a pivot `a := L` inside a monomial `m*a` produces
// `m*L`, exactly.  This is the operation that makes every fact usable at
// `W * fact`.
#[test]
fn a_pivot_substitution_inside_a_monomial_is_exact() {
    let w = q("W");
    let a = q("a");
    let b = q("b");
    let c = q("c");

    // The source is exactly the monomial `W*a`.
    let mut equation = LinearEquation::zero();
    equation.add_monomial(Monomial::product(&w, &a), BasePoly::constant(1));

    // Substitute `a := b + c`.
    let mut replacement = LinearEquation::zero();
    replacement.add_term(b.clone(), BasePoly::constant(1));
    replacement.add_term(c.clone(), BasePoly::constant(1));
    let result = equation.substitute(&a, &replacement);

    // The result is `W*b + W*c` — the monomial distributed, not dropped.
    assert_eq!(
        result.coefficient_of(&Monomial::product(&w, &b)),
        Some(&BasePoly::constant(1)),
        "the substitution puts W*b in the result: {}",
        render(&result)
    );
    assert_eq!(
        result.coefficient_of(&Monomial::product(&w, &c)),
        Some(&BasePoly::constant(1)),
        "the substitution puts W*c in the result: {}",
        render(&result)
    );
    assert_eq!(
        result.coefficient_of(&Monomial::of(a.clone())),
        None,
        "no bare pivot survives: {}",
        render(&result)
    );

    // A degree-1 occurrence is substituted the same way, so the monomial view
    // is a strict generalisation of the old singleton-key behaviour.
    let mut linear = LinearEquation::zero();
    linear.add_term(a.clone(), BasePoly::constant(2));
    let substituted = linear.substitute(&a, &replacement);
    assert_eq!(substituted.coefficient(&b), Some(&BasePoly::constant(2)));
    assert_eq!(substituted.coefficient(&c), Some(&BasePoly::constant(2)));
    println!("(W*a)[a := b+c] = {}", render(&result));
}

// T11.39.1: the ghost is triggered from the obstruction direction
// `2 EXP (64*x9)*x1[x9]`, and when the index steps by one its step is
// `W' = B*W` (`EXP_ADD`).
#[test]
fn the_exponential_ghost_steps_by_b_when_the_index_steps_by_one() {
    let direction = q("x1[x9]").weighted(SymbolicWeight::symbolic("x9"));
    let monomial = Monomial::of(direction);
    let ghost = ExponentialGhost::from_obstruction(&monomial, 1)
        .expect("the obstruction direction names a symbolic index");

    assert_eq!(ghost.index(), "x9", "the index is read from the weight");
    assert_eq!(ghost.step(), 1);

    let step = ghost.step_relation();
    assert_eq!(
        step.coefficient(&ghost.next_quantity()),
        Some(&BasePoly::constant(1)),
        "the post-ghost W' has coefficient 1"
    );
    assert_eq!(
        step.coefficient(&ghost.quantity()),
        Some(&BasePoly::base_pow(1).neg()),
        "W' - B*W = 0: the ghost steps by B"
    );
    assert!(
        step.same_as(&{
            let mut expected = LinearEquation::zero();
            expected.add_term(ghost.next_quantity(), BasePoly::constant(1));
            expected.add_term(ghost.quantity(), BasePoly::base_pow(1).neg());
            expected
        }),
        "the step is exactly W' = B*W"
    );
    println!("ghost step: {}", render(&step));
}

// T11.39.1: the three T11.36.4 admission facts are recorded — defined from a
// real register, initial value 1, and contributing to the invariant.
#[test]
fn the_exponential_ghost_records_initial_value_and_contribution() {
    let direction = q("x1[x9]").weighted(SymbolicWeight::symbolic("x9"));
    let ghost = ExponentialGhost::from_obstruction(&Monomial::of(direction), 1)
        .expect("the obstruction direction names a symbolic index");

    let admission = ghost.admission();
    assert!(
        !admission.defined_from.is_empty(),
        "the ghost is defined from a real register/array read"
    );
    assert_eq!(
        admission.initial_value,
        BasePoly::constant(1),
        "the initial value at f = 0 is 2 EXP 0 = 1"
    );
    assert!(
        admission.contributes,
        "the ghost contributes to the invariant"
    );

    let initial = ghost.initial_value();
    assert_eq!(initial.value, BasePoly::constant(1));
    assert_eq!(initial.index, "x9");
    let contribution = ghost.contribution();
    assert!(contribution.contributes);
    assert!(
        contribution.reason.contains("positional weight"),
        "the contribution is recorded with its reason: {}",
        contribution.reason
    );
    println!(
        "admission: defined_from `{}`, initial `{}`, contributes {}",
        admission.defined_from,
        admission.initial_value.render(Base::Symbol),
        admission.contributes
    );
}

// T11.39.3: the frame is the difference `Z' = Z + W*zn - W*zo`, and carries no
// remainder atom.  Relation (1) disappears rather than being solved.
#[test]
fn the_frame_is_a_difference_and_has_no_remainder_atom() {
    let frame = FrameDifference {
        whole: q("Z_k"),
        whole_next: q("Z_{k+1}"),
        weight: q("W"),
        fresh: q("x1[x9]'"),
        old: q("x1[x9]"),
    };
    let relation = frame.relation();

    assert!(
        !frame.has_remainder_atom(),
        "the difference carries no remainder/complement atom: {}",
        render(&relation)
    );
    assert_eq!(relation.terms().len(), 4, "Z', Z, W*zn, W*zo");
    assert_eq!(
        relation.coefficient(&q("Z_{k+1}")),
        Some(&BasePoly::constant(1))
    );
    assert_eq!(
        relation.coefficient(&q("Z_k")),
        Some(&BasePoly::constant(-1))
    );
    assert_eq!(
        relation.coefficient_of(&Monomial::product(&q("W"), &q("x1[x9]'"))),
        Some(&BasePoly::constant(-1)),
        "the fresh limb enters as -W*zn"
    );
    assert_eq!(
        relation.coefficient_of(&Monomial::product(&q("W"), &q("x1[x9]"))),
        Some(&BasePoly::constant(1)),
        "the old limb leaves as +W*zo"
    );
    assert!(
        relation
            .terms()
            .iter()
            .all(|(monomial, _)| monomial.as_quantity().is_some() || monomial.degree() == 2),
        "every key is a quantity or a ghost product"
    );
    println!("frame: {}", render(&relation));
}

// T11.39.5 / T11.39.6(a): the real `madd` chain returns a `Candidate` on the
// residual-monomial discovery branch, with the expected residual, generator,
// invariant and certificate produced by the engine.
#[test]
fn the_madd_discovery_returns_a_candidate_with_the_discovery_branch() {
    let (summation, outer) = decoded_chain();
    let result = discover_madd_correction(&outer, &summation, &SearchBudget::default())
        .expect("the frame system is built from the decoded chain");

    println!("D_T F = {}", render(&result.residual));
    println!(
        "generators: {}",
        tekmerion::tools::arith_derive::render_monomials(&result.generators)
    );
    println!(
        "chosen: {}",
        result
            .chosen
            .iter()
            .map(|(monomial, coefficient)| format!(
                "({})*{}",
                coefficient.render(Base::Symbol),
                monomial.render()
            ))
            .collect::<Vec<_>>()
            .join(" + ")
    );
    println!("G = {}", render(&result.potential));
    println!("I = {}", render(&result.invariant));
    println!("D_T I = {}", render(&result.invariant_residual));
    println!(
        "certificate D_T I = {}",
        render(&result.certificate_residual)
    );

    match &result.outcome {
        DiscoveryOutcome::Candidate { branch, .. } => {
            assert_eq!(
                *branch,
                DiscoveryBranch::ResidualMonomial,
                "the candidate is on the residual-monomial discovery branch"
            );
        }
        other => panic!("the madd frame discovery must return a Candidate, got {other:?}"),
    }

    // The residual has the expected shape `W*C - B*W*C'`.
    let w = q("W");
    let c = q("C_k");
    let c_next = q("C_{k+1}");
    assert_eq!(
        result.residual.coefficient_of(&Monomial::product(&w, &c)),
        Some(&BasePoly::constant(1)),
        "the residual names +W*C: {}",
        render(&result.residual)
    );
    assert_eq!(
        result
            .residual
            .coefficient_of(&Monomial::product(&w, &c_next)),
        Some(&BasePoly::base_pow(1).neg()),
        "the residual names -B*W*C': {}",
        render(&result.residual)
    );

    // G = -W*C, I = Z + W*C - S, and D_T I = 0.
    assert_eq!(
        result.potential.coefficient_of(&Monomial::product(&w, &c)),
        Some(&BasePoly::constant(-1)),
        "G = -W*C: {}",
        render(&result.potential)
    );
    let invariant = &result.invariant;
    assert_eq!(
        invariant.coefficient(&q("Z_k")),
        Some(&BasePoly::constant(1))
    );
    assert_eq!(
        invariant.coefficient(&q("S_k")),
        Some(&BasePoly::constant(-1))
    );
    assert_eq!(
        invariant.coefficient_of(&Monomial::product(&w, &c)),
        Some(&BasePoly::constant(1)),
        "I = Z + W*C - S: {}",
        render(invariant)
    );
    assert!(
        result.invariant_residual.is_zero(),
        "D_T I = 0, got {}",
        render(&result.invariant_residual)
    );

    // The certificate view is `D_T I = W*(per-pass)`: the pre-pass residual is
    // the ghost weight times the per-pass left-hand side.
    let certificate = render(&result.certificate_residual);
    assert!(
        certificate.contains("*x1[x9]") || certificate.contains("W*C_k"),
        "the certificate is W times the per-pass step: {certificate}"
    );
}

// T11.39.5: the discovered generator is named by the residual monomials.  Every
// proposed generator is a degree-2 monomial `W*q` with `q` a state atom that
// steps with the transition, and the chosen one is exactly the residual's.
#[test]
fn the_discovered_generator_is_named_by_the_residual_monomials() {
    let (summation, outer) = decoded_chain();
    let result = discover_madd_correction(&outer, &summation, &SearchBudget::default())
        .expect("the frame system is built from the decoded chain");

    let w = q("W");
    let residual_monomials: BTreeMap<Monomial, BasePoly> = result.residual.canonical_monomials();

    // The generator `W*C` is a residual monomial (up to sign): it is named by the
    // residual, not supplied.
    let generator = Monomial::product(&w, &q("C_k"));
    assert!(
        result.generators.contains(&generator),
        "the generator W*C is proposed from the residual: {:?}",
        result.generators
    );
    assert!(
        residual_monomials.contains_key(&generator),
        "W*C is a residual monomial"
    );

    // Every proposed generator is a degree-2 `W*q` with q a versioned atom, and
    // every one is drawn from the residual support.
    for monomial in &result.generators {
        assert!(
            monomial.degree() == 2 && monomial.contains(&w),
            "a generator is a ghost product: {}",
            monomial.render()
        );
        assert!(
            residual_monomials.contains_key(monomial),
            "the generator {} comes from the residual",
            monomial.render()
        );
    }
    // `W*C'` names an atom with no post-state image (there is no `C''`), so it
    // is not proposed; the mechanism picks the generator it can step.
    assert!(
        !result
            .generators
            .contains(&Monomial::product(&w, &q("C_{k+1}"))),
        "an atom with no post image does not propose a generator"
    );

    assert_eq!(result.chosen.len(), 1, "one generator is chosen");
    assert_eq!(
        result.chosen[0].0, generator,
        "the chosen generator is exactly the residual monomial W*C"
    );
    println!(
        "chosen generator {} with coefficient {}",
        result.chosen[0].0.render(),
        result.chosen[0].1.render(Base::Symbol)
    );
}

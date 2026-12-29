//! T11.113.5 (XCII.713) — obstruction-directed carry-bound discovery and
//! canonical relational form/emission pre-flight.
//!
//! The concrete instance is grounded in the private development-corpus routine
//! `bignum_demont_dev_n4` (fixture
//! `tests/fixtures/xcii707/bignum_demont_dev_n4.dis`, decoded from
//! `research/dev-corpus/mont/bignum_demont_dev_n4.o`).  Its `sbcs x4, x4, x6`
//! step lifts to the borrow recurrence
//! `x4@0 + B*c2 = x4@1 + x6@0 + c1`; the missing relationship is the typed
//! borrow bound `0 <= c2 <= 1` with an explicit nonnegative complement witness
//! `r_complement = 1 - c2`.

use tekmerion::tools::arith_derive::{
    carry_relation_from_step_equation, discover_relationships, emit_preflight, lift_body, Arch,
    CandidateOutcome, CandidateStatus, CanonicalRefusal, CanonicalRelationSet, ExactInt, Fraction,
    LinearForm, MachineSemantics, RelationalRelation, RelationshipCandidate, RelationshipClass,
    RelationshipRefusal, SuppliedNonnegativityWitness, VerificationEvidence, VerificationOutcome,
};
use tekmerion::tools::derive::{Form, Step};
use tekmerion::tools::disasm::{parse_disassembly, trim_x86_prefix};
use tekmerion::tools::sha256;

const DEMONT_ARM_FIXTURE: &str = include_str!("fixtures/xcii707/bignum_demont_dev_n4.dis");
const DEMONT_X86_LG_FIXTURE: &str = include_str!("fixtures/xcii707/bignum_demont_x86_lg_n4.dis");

fn rat(value: i64) -> Fraction {
    Fraction::from_i64(value)
}

fn base() -> Fraction {
    Fraction::from_exact_int(ExactInt::from_u128(1u128 << 64))
}

fn linear(terms: &[(&str, Fraction)], constant: i64) -> LinearForm {
    let mut form = LinearForm::zero();
    for (atom, coefficient) in terms {
        form.atom(atom, coefficient.clone());
    }
    if constant != 0 {
        form = form.with_constant(rat(constant));
    }
    form
}

fn render_fraction(value: &Fraction) -> String {
    if value.is_integer() {
        format!("{}", value.numerator())
    } else {
        format!("{}/{}", value.numerator(), value.denominator())
    }
}

fn render_form(form: &LinearForm) -> String {
    let mut parts: Vec<String> = form
        .atoms()
        .map(|atom| format!("{}*{atom}", render_fraction(&form.coefficient(atom))))
        .collect();
    if !form.constant().is_zero() {
        parts.push(format!("const={}", render_fraction(form.constant())));
    }
    if parts.is_empty() {
        "0".to_string()
    } else {
        parts.join("+")
    }
}

fn render_verification(verification: &VerificationEvidence) -> String {
    match verification {
        VerificationEvidence::CertifiedCarryBound(certificate) => format!(
            "CertifiedCarryBound(atom={},upper={},residue={},witness={}@{},semantics_facts={},rank={}/{},lambda=[{}],D={},mu=[{}])",
            certificate.atom,
            render_fraction(&certificate.upper),
            certificate.residue_atom,
            certificate.witness.source,
            render_fraction(&certificate.witness.lower),
            certificate.semantics_facts,
            certificate.rank_facts,
            certificate.rank_with_relation,
            certificate
                .lambda
                .iter()
                .map(render_fraction)
                .collect::<Vec<_>>()
                .join(","),
            certificate.denominator,
            certificate
                .mu
                .iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
        VerificationEvidence::ExactLinearSpan {
            semantics_facts,
            rank_facts,
            rank_with_relation,
            lambda,
            denominator,
            mu,
        } => format!(
            "ExactLinearSpan(semantics_facts={semantics_facts},rank={rank_facts}/{rank_with_relation},lambda=[{}],D={denominator},mu=[{}])",
            lambda
                .iter()
                .map(render_fraction)
                .collect::<Vec<_>>()
                .join(","),
            mu.iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
        VerificationEvidence::SuppliedExactWitness { detail } => {
            format!("SuppliedExactWitness({detail})")
        }
        VerificationEvidence::CertifiedMaskMeaning(certificate) => format!(
            "CertifiedMaskMeaning({}; rows={})",
            certificate.meaning.render(),
            certificate.and_rows.len()
        ),
        VerificationEvidence::CertifiedSignedProduct(certificate) => format!(
            "CertifiedSignedProduct({}; relations={})",
            certificate.form.render(),
            certificate.relations.len()
        ),
    }
}

fn demont_n4_steps() -> Vec<Step> {
    let steps = parse_disassembly(DEMONT_ARM_FIXTURE);
    assert_eq!(steps.len(), 26, "the decoded fixture has 25 body + ret");
    steps
}

/// Convert a lifted `StepEquation` to its exact rational linear form over QQ,
/// substituting the 64-bit limb base `B = 2^64` as an exact integer constant.
/// This is the same recurrence encoded by `StepEquation::linear_over_labels`
/// (which keeps `B` symbolic), with `B` evaluated at the decoded limb width.
fn step_equation_form(equation: &tekmerion::tools::arith_derive::StepEquation) -> LinearForm {
    let b = base();
    let mut form = LinearForm::zero();
    let mut add = |name: &str, coefficient: Fraction| {
        if name.is_empty() || matches!(name, "xzr" | "wzr" | "0" | "0x0") {
            return;
        }
        form.atom(name, coefficient);
    };
    match equation.form {
        Form::Add => {
            add(&equation.result, rat(1));
            add(&equation.left, rat(-1));
            add(&equation.right, rat(-1));
        }
        Form::Sub => {
            add(&equation.left, rat(1));
            add(&equation.result, rat(-1));
            add(&equation.right, rat(-1));
        }
    }
    if let Some(carry_out) = &equation.carry_out {
        form.atom(&carry_out.register, b);
    }
    if let Some(carry_in) = &equation.carry_in {
        form.atom(&carry_in.register, rat(-1));
    }
    form
}

struct CarryBoundFixture {
    facts: Vec<LinearForm>,
    target: LinearForm,
    semantics: MachineSemantics,
    candidates: Vec<RelationshipCandidate>,
    carry_atom: String,
    residue_atom: String,
    decoded_fact: LinearForm,
}

fn concrete_fixture() -> CarryBoundFixture {
    let steps = demont_n4_steps();
    let equations = lift_body(Arch::Arm, &steps).expect("demont n4 carry chain lifts");
    assert_eq!(
        equations.len(),
        6,
        "six carry-consuming updates in demont n4"
    );
    let first = &equations[0];
    assert_eq!(
        first.form,
        Form::Sub,
        "the first lifted update is a subtract"
    );
    assert_eq!(
        (
            first.left.as_str(),
            first.result.as_str(),
            first.right.as_str()
        ),
        ("x4@0", "x4@1", "x6@2"),
        "the first lifted update is `sbcs x4, x4, x6`"
    );
    let carry_atom = first
        .carry_out
        .as_ref()
        .expect("sbcs writes the borrow flag")
        .register
        .clone();
    assert_eq!(carry_atom, "c2");

    let decoded_fact = step_equation_form(first);
    let residue_atom = "r_borrow_complement".to_string();
    let carry_bound = RelationshipCandidate::CarryBound {
        atom: carry_atom.clone(),
        upper: rat(1),
        residue_atom: residue_atom.clone(),
    };
    let carry_relation = carry_bound
        .linear_relation()
        .expect("the carry-bound witness relation linearises");
    let target = carry_relation.scale(&base()).sub(&decoded_fact);

    let zero_effect = RelationshipCandidate::CarryBound {
        atom: "c1".to_string(),
        upper: rat(1),
        residue_atom: "r_borrow_in_complement".to_string(),
    };
    let zero_effect_relation = zero_effect
        .linear_relation()
        .expect("the zero-effect witness relation linearises");
    let false_bound = RelationshipCandidate::CarryBound {
        atom: carry_atom.clone(),
        upper: rat(0),
        residue_atom: "r_false".to_string(),
    };
    let unverified = RelationshipCandidate::CarryBound {
        atom: carry_atom.clone(),
        upper: rat(1),
        residue_atom: "r_unwitnessed".to_string(),
    };
    let unwitnessed_relation = unverified
        .linear_relation()
        .expect("the unwitnessed candidate still has a diagnostic relation");
    let invalid = RelationshipCandidate::CarryBound {
        atom: carry_atom.clone(),
        upper: rat(1),
        residue_atom: carry_atom.clone(),
    };

    let facts = vec![decoded_fact.clone(), zero_effect_relation.clone()];
    let semantics = MachineSemantics::new(vec![
        decoded_fact.clone(),
        carry_relation.clone(),
        zero_effect_relation,
        unwitnessed_relation,
        linear(&[("c2", rat(1))], -1),
        linear(&[("r_false", rat(1))], 0),
    ])
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        &residue_atom,
        "decoded 64-bit subtract borrow is 0 or 1, so its complement 1 - borrow is nonnegative",
    ))
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        "r_borrow_in_complement",
        "decoded 64-bit incoming borrow is 0 or 1, so its complement is nonnegative",
    ))
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        "r_false",
        "supplied complement witness for the false zero-upper bound control",
    ));

    CarryBoundFixture {
        facts,
        target,
        semantics,
        candidates: vec![carry_bound, zero_effect, false_bound, unverified, invalid],
        carry_atom,
        residue_atom,
        decoded_fact,
    }
}

#[test]
fn obstruction_witness_selects_the_concrete_decoded_carry_bound() {
    let fixture = concrete_fixture();
    let discovered = discover_relationships(
        &fixture.facts,
        &fixture.target,
        &fixture.candidates,
        &fixture.semantics,
    )
    .expect("no budget stop")
    .expect("the target is out of span before the carry bound is supplied");

    assert!(discovered.is_closed(), "the target must be closed");
    assert!(
        discovered.is_minimal,
        "the relationship set must be minimal"
    );
    assert_eq!(
        discovered.relationships.len(),
        1,
        "the single carry bound closes the target"
    );
    let relationship = &discovered.relationships[0];
    assert_eq!(relationship.class, RelationshipClass::CarryBound);
    assert_eq!(relationship.candidate_index, 0);
    assert_eq!(
        relationship.candidate.render(),
        "0 <= c2 <= 1 [residue r_borrow_complement, r_borrow_complement >= 0]"
    );
    assert!(!relationship.obstruction_dot.is_zero());

    // The obstruction witness is a real certificate: A v = 0 and e^T v != 0.
    let witness = &discovered.obstruction.witness;
    assert!(witness.satisfies(&fixture.facts, &fixture.target));
    assert!(
        witness.coordinate(&fixture.residue_atom) != Fraction::zero(),
        "the witness has support on the missing complement coordinate"
    );
    assert!(
        witness.support().contains(&fixture.residue_atom.as_str()),
        "the witness support names the complement atom"
    );

    // The typed carry-bound certificate carries both the exact linear span
    // data and the explicit supplied nonnegativity witness.
    match &relationship.verification {
        VerificationEvidence::CertifiedCarryBound(certificate) => {
            assert_eq!(certificate.atom, fixture.carry_atom);
            assert_eq!(certificate.upper, rat(1));
            assert_eq!(certificate.residue_atom, fixture.residue_atom);
            assert_eq!(certificate.witness.atom, fixture.residue_atom);
            assert_eq!(certificate.witness.lower, Fraction::zero());
            assert!(certificate.witness.source.contains("nonnegative"));
            assert_eq!(certificate.semantics_facts, fixture.semantics.facts.len());
            assert_eq!(certificate.rank_facts, certificate.rank_with_relation);
            assert_eq!(certificate.lambda.len(), fixture.semantics.facts.len());
            assert_eq!(certificate.mu.len(), fixture.semantics.facts.len());
            assert!(!certificate.denominator.is_zero());
            // Reconstruct the candidate relation exactly from the recorded
            // rational certificate coefficients.
            let mut reconstructed = LinearForm::zero();
            for (coefficient, fact) in certificate
                .lambda
                .iter()
                .zip(fixture.semantics.facts.iter())
            {
                reconstructed = reconstructed.sub(&fact.scale(&coefficient.neg()));
            }
            let relation = &relationship.relation;
            let mut atoms: Vec<String> = reconstructed.atoms().cloned().collect();
            atoms.extend(relation.atoms().cloned());
            atoms.sort();
            atoms.dedup();
            for atom in &atoms {
                assert_eq!(
                    reconstructed.coefficient(atom),
                    relation.coefficient(atom),
                    "certificate reconstruction coefficient of {atom}"
                );
            }
            assert_eq!(reconstructed.constant(), relation.constant());
            let _ = (&certificate.denominator, &certificate.mu);
        }
        other => panic!("expected a typed CertifiedCarryBound, got {other:?}"),
    }

    // Dispositions: adopted carry bound, zero-effect candidate not selected,
    // missing-witness candidate refused, degenerate candidate refused.
    assert_eq!(
        discovered.candidate_dispositions[0].status,
        CandidateStatus::Adopted {
            relationship_index: 0
        }
    );
    assert_eq!(
        discovered.candidate_dispositions[1].status,
        CandidateStatus::NotSelected {
            obstruction_dot: Fraction::zero()
        }
    );
    assert!(matches!(
        &discovered.candidate_dispositions[2].status,
        CandidateStatus::Refused(RelationshipRefusal::FalseUnderFacts { class, .. })
            if *class == RelationshipClass::CarryBound
    ));
    assert!(matches!(
        &discovered.candidate_dispositions[3].status,
        CandidateStatus::Refused(RelationshipRefusal::NeedsNonnegativityWitness {
            atom,
            ..
        }) if atom == &fixture.carry_atom
    ));
    assert!(matches!(
        &discovered.candidate_dispositions[4].status,
        CandidateStatus::Refused(RelationshipRefusal::InvalidCandidate { .. })
    ));

    // Every step records the candidate evaluations and exact refusal strings.
    let step = &discovered.trace[0];
    assert_eq!(step.witness, *witness);
    assert!(matches!(
        &step.evaluations[0].outcome,
        CandidateOutcome::Adopted { .. }
    ));
    assert!(matches!(
        &step.evaluations[1].outcome,
        CandidateOutcome::NotSelected { .. }
    ));
    assert!(matches!(
        &step.evaluations[2].outcome,
        CandidateOutcome::Refused(RelationshipRefusal::FalseUnderFacts { .. })
    ));
    assert!(matches!(
        &step.evaluations[3].outcome,
        CandidateOutcome::Refused(RelationshipRefusal::NeedsNonnegativityWitness { .. })
    ));
    assert!(matches!(
        &step.evaluations[4].outcome,
        CandidateOutcome::Refused(RelationshipRefusal::InvalidCandidate { .. })
    ));
}

#[test]
fn false_and_unverified_carry_bounds_are_rejected() {
    // False bound: the supplied exact facts pin c2 = 1 and r_false = 0, so the
    // claimed bound `0 <= c2 <= 0` (relation c2 + r_false = 0) is refuted.
    let false_candidate = RelationshipCandidate::CarryBound {
        atom: "c2".to_string(),
        upper: rat(0),
        residue_atom: "r_false".to_string(),
    };
    let false_semantics = MachineSemantics::new(vec![
        linear(&[("c2", rat(1))], -1),
        linear(&[("r_false", rat(1))], 0),
    ])
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        "r_false",
        "supplied zero complement witness",
    ));
    match false_semantics
        .verify_candidate(&false_candidate, &Default::default())
        .expect("no budget stop")
    {
        VerificationOutcome::Refused(RelationshipRefusal::FalseUnderFacts {
            class,
            relation,
            ..
        }) => {
            assert_eq!(class, RelationshipClass::CarryBound);
            assert_eq!(relation, "0 <= c2 <= 0 [residue r_false, r_false >= 0]");
        }
        other => panic!("expected FalseUnderFacts, got {other:?}"),
    }
    let false_discovery = discover_relationships(
        &false_semantics.facts[..1],
        &linear(&[("c2", rat(1)), ("r_false", rat(1))], 0),
        &[false_candidate],
        &false_semantics,
    )
    .expect("no budget stop")
    .expect("the false bound target is out of span");
    assert!(false_discovery.relationships.is_empty());
    assert!(!false_discovery.is_closed());
    assert!(matches!(
        &false_discovery.candidate_dispositions[0].status,
        CandidateStatus::Refused(RelationshipRefusal::FalseUnderFacts { .. })
    ));

    // Unverified bound: the exact complement relation is present, but no
    // nonnegativity witness for the residue was supplied.
    let fixture = concrete_fixture();
    let candidate = RelationshipCandidate::CarryBound {
        atom: fixture.carry_atom.clone(),
        upper: rat(1),
        residue_atom: fixture.residue_atom.clone(),
    };
    let no_witness = MachineSemantics::new(fixture.semantics.facts.clone());
    match no_witness
        .verify_candidate(&candidate, &Default::default())
        .expect("no budget stop")
    {
        VerificationOutcome::Refused(RelationshipRefusal::NeedsNonnegativityWitness {
            atom,
            lower,
            upper,
        }) => {
            assert_eq!(atom, fixture.carry_atom);
            assert_eq!(*lower, Fraction::zero());
            assert_eq!(*upper, rat(1));
        }
        other => panic!("expected NeedsNonnegativityWitness, got {other:?}"),
    }
    // A witness with a negative lower endpoint does not establish
    // nonnegativity and is refused the same way.
    let negative_witness = MachineSemantics::new(fixture.semantics.facts.clone())
        .with_nonnegativity(
            SuppliedNonnegativityWitness::new("r_borrow_complement", "invalid negative witness")
                .with_lower(rat(-1)),
        );
    assert!(matches!(
        negative_witness
            .verify_candidate(&candidate, &Default::default())
            .expect("no budget stop"),
        VerificationOutcome::Refused(RelationshipRefusal::NeedsNonnegativityWitness { .. })
    ));
    // The exact relation is also missing under empty facts: fail closed as
    // NotEntailed, never adopted.
    let no_relation =
        MachineSemantics::new(vec![]).with_nonnegativity(SuppliedNonnegativityWitness::new(
            "r_borrow_complement",
            "supplied complement nonnegativity",
        ));
    assert!(matches!(
        no_relation
            .verify_candidate(&candidate, &Default::default())
            .expect("no budget stop"),
        VerificationOutcome::Refused(RelationshipRefusal::NotEntailed { .. })
    ));
}

fn decoded_x86_load_slice() -> Vec<Step> {
    let all = parse_disassembly(DEMONT_X86_LG_FIXTURE);
    let trimmed = trim_x86_prefix(all, "xcii707-fixture").expect("trimmed x86 fixture");
    let loads: Vec<Step> = trimmed
        .into_iter()
        .filter(|step| {
            step.mnemonic == "mov"
                && step.operands.len() == 2
                && step.operands[1].contains('[')
                && !step.operands[0].contains('[')
        })
        .take(4)
        .collect();
    assert_eq!(
        loads.len(),
        4,
        "the dev fixture starts with four limb loads"
    );
    loads
}

fn canonical_carry_relations() -> Vec<RelationalRelation> {
    let steps = demont_n4_steps();
    let equations = lift_body(Arch::Arm, &steps).expect("demont n4 carry chain lifts");
    equations
        .iter()
        .filter(|equation| equation.carry_out.is_some())
        .map(|equation| {
            carry_relation_from_step_equation(equation)
                .expect("every carry-writing equation lowers to a carry recurrence")
        })
        .collect()
}

#[test]
fn canonical_transition_form_is_schedule_and_alias_invariant() {
    let steps = decoded_x86_load_slice();
    let forward = emit_preflight("x86", &steps, canonical_carry_relations(), None)
        .expect("the decoded load slice pre-flights");
    assert_eq!(forward.transition.certificate.transitions.len(), 4);
    assert!(forward.transition.schedule_obligations.is_empty());

    // Two independent loads in the reverse order normalise to the same
    // canonical transition form and fingerprint.
    let mut reversed = steps.clone();
    reversed.swap(0, 3);
    reversed.swap(1, 2);
    let backward = emit_preflight("x86", &reversed, canonical_carry_relations(), None)
        .expect("the reversed independent loads pre-flight");
    assert_eq!(forward.transition.render(), backward.transition.render());
    assert_eq!(
        forward.transition.fingerprint(),
        backward.transition.fingerprint()
    );
    assert_eq!(forward.fingerprint(), backward.fingerprint());
    forward
        .transition
        .validate_against("x86", &reversed)
        .expect("the canonical form validates the equivalent schedule");

    // Width-alias register spellings decode to the same canonical transition
    // form where the semantics is valid.
    let aliased: Vec<Step> = steps
        .iter()
        .map(|step| {
            let mut copy = step.clone();
            if let Some(first) = copy.operands.first_mut() {
                *first = match first.as_str() {
                    "r8" => "r8d".to_string(),
                    "r9" => "r9d".to_string(),
                    "r10" => "r10d".to_string(),
                    "r11" => "r11d".to_string(),
                    other => other.to_string(),
                };
            }
            copy
        })
        .collect();
    let alias_form = emit_preflight("x86", &aliased, canonical_carry_relations(), None)
        .expect("the width-alias load slice pre-flights");
    assert_eq!(
        forward.transition.fingerprint(),
        alias_form.transition.fingerprint()
    );
    assert_eq!(forward.fingerprint(), alias_form.fingerprint());

    // A mismatched expected fingerprint is refused by name.
    let expected = forward.fingerprint();
    let refused = emit_preflight(
        "x86",
        &reversed,
        canonical_carry_relations(),
        Some("0000000000000000000000000000000000000000000000000000000000000000"),
    )
    .expect_err("a wrong expected fingerprint must refuse");
    assert!(matches!(
        refused,
        CanonicalRefusal::MismatchedEmission { .. }
    ));
    let mut altered = steps.clone();
    altered[0].operands[0] = "rax".to_string();
    let mismatch = forward
        .transition
        .validate_against("x86", &altered)
        .expect_err("a different canonical form must mismatch");
    assert!(matches!(
        mismatch,
        CanonicalRefusal::MismatchedTransition { .. }
    ));
    assert_eq!(
        emit_preflight("x86", &steps, canonical_carry_relations(), Some(&expected))
            .expect("the matching fingerprint validates")
            .fingerprint(),
        expected
    );
}

#[test]
fn canonical_relation_set_and_reordering_refusals_are_typed() {
    let relations = canonical_carry_relations();
    assert_eq!(relations.len(), 5, "five carry-writing sbcs equations");
    let canonical =
        CanonicalRelationSet::canonical(relations.clone()).expect("canonical relation set");
    assert_eq!(canonical.relations.len(), 5);
    assert_eq!(canonical.lowered_equations().expect("all lower").len(), 5);

    // Reversing the input yields the same canonical fingerprint.
    let mut reversed = relations.clone();
    reversed.reverse();
    let reordered =
        CanonicalRelationSet::canonical(reversed.clone()).expect("canonical relation set");
    assert_eq!(canonical.render(), reordered.render());
    assert_eq!(canonical.fingerprint(), reordered.fingerprint());

    // A non-canonical order is refused by the strict validator.
    assert!(matches!(
        CanonicalRelationSet::validate_canonical(&reversed),
        Err(CanonicalRefusal::NotCanonicalRelations { .. })
    ));
    // A duplicate relation is refused by the strict validator.
    let mut duplicated = canonical.relations.clone();
    duplicated.push(canonical.relations[0].clone());
    assert!(matches!(
        CanonicalRelationSet::validate_canonical(&duplicated),
        Err(CanonicalRefusal::NotCanonicalRelations { .. })
    ));
    // An empty relation set is refused.
    assert!(matches!(
        CanonicalRelationSet::canonical(Vec::new()),
        Err(CanonicalRefusal::EmptyRelations)
    ));
    // An invalid relation is refused with the relational-IR error.
    let bad = RelationalRelation::Carry(tekmerion::tools::arith_derive::CarryRecurrence {
        base_bits: 0,
        result: None,
        side_terms: Vec::new(),
        next_carry: tekmerion::tools::arith_derive::Quantity::value("c"),
        carry_positive: true,
        sources: Vec::new(),
        previous_carry: None,
    });
    assert!(matches!(
        CanonicalRelationSet::canonical(vec![bad]),
        Err(CanonicalRefusal::Relations(_))
    ));

    // A proposed reordering that violates a dependency is refused.
    let adds = Step::new(
        1,
        "adds",
        vec!["x6".to_string(), "x6".to_string(), "x8".to_string()],
    );
    let adcs = Step::new(
        2,
        "adcs",
        vec!["x7".to_string(), "x7".to_string(), "xzr".to_string()],
    );
    assert!(matches!(
        canonical_transition_reordering("arm", &[adds.clone(), adcs.clone()], &[adcs, adds]),
        Err(CanonicalRefusal::Reordering(_))
    ));

    // The final consuming `sbc` has no carry output and is refused as a carry
    // recurrence instead of being approximated.
    let steps = demont_n4_steps();
    let equations = lift_body(Arch::Arm, &steps).expect("demont n4 carry chain lifts");
    let final_equation = equations
        .last()
        .expect("the chain has a final consuming equation");
    assert!(final_equation.carry_out.is_none());
    assert!(matches!(
        carry_relation_from_step_equation(final_equation),
        Err(CanonicalRefusal::UnsupportedStepEquation { .. })
    ));
}

fn canonical_transition_reordering(
    arch: &str,
    original: &[Step],
    proposed: &[Step],
) -> Result<(), CanonicalRefusal> {
    tekmerion::tools::arith_derive::CanonicalTransitionForm::validate_reordering(
        arch, original, proposed,
    )
}

#[test]
fn deterministic_carry_bound_report_and_digest() {
    let fixture = concrete_fixture();
    let discovered = discover_relationships(
        &fixture.facts,
        &fixture.target,
        &fixture.candidates,
        &fixture.semantics,
    )
    .expect("no budget stop")
    .expect("target out of span");

    let steps = demont_n4_steps();
    let equations = lift_body(Arch::Arm, &steps).expect("demont n4 lifts");
    let x86_steps = decoded_x86_load_slice();
    let emission = emit_preflight("x86", &x86_steps, canonical_carry_relations(), None)
        .expect("emission canonical form");

    let mut text = String::new();
    text.push_str("experiment=XCII.713\n");
    text.push_str(&format!(
        "input_fixture=tests/fixtures/xcii707/bignum_demont_dev_n4.dis bytes={} sha256={}\n",
        DEMONT_ARM_FIXTURE.len(),
        sha256::hex(DEMONT_ARM_FIXTURE.as_bytes())
    ));
    text.push_str(&format!(
        "input_fixture_x86=tests/fixtures/xcii707/bignum_demont_x86_lg_n4.dis bytes={} sha256={}\n",
        DEMONT_X86_LG_FIXTURE.len(),
        sha256::hex(DEMONT_X86_LG_FIXTURE.as_bytes())
    ));
    text.push_str(&format!(
        "lifted_equations={} carry_recursions={}\n",
        equations.len(),
        canonical_carry_relations().len()
    ));
    text.push_str(&format!(
        "decoded_step=form=Sub result={} left={} right={} carry_in={} carry_out={}\n",
        equations[0].result,
        equations[0].left,
        equations[0].right,
        equations[0]
            .carry_in
            .as_ref()
            .map(|c| c.register.as_str())
            .unwrap_or("none"),
        equations[0]
            .carry_out
            .as_ref()
            .map(|c| c.register.as_str())
            .unwrap_or("none")
    ));
    text.push_str(&format!(
        "decoded_fact={}\ntarget={}\n",
        render_form(&fixture.decoded_fact),
        render_form(&fixture.target)
    ));
    text.push_str(&format!(
        "obstruction class={:?} rule={} witness={}\n",
        discovered.obstruction.class,
        discovered.obstruction.rule,
        discovered.obstruction.witness.render()
    ));
    text.push_str(&format!(
        "closed={} minimal={} relationships={}\n",
        discovered.is_closed(),
        discovered.is_minimal,
        discovered.relationships.len()
    ));
    for relationship in &discovered.relationships {
        text.push_str(&format!(
            "adopted class={} candidate={} relation={} dot={} verification={}\n",
            relationship.class,
            relationship.candidate.render(),
            render_form(&relationship.relation),
            render_fraction(&relationship.obstruction_dot),
            render_verification(&relationship.verification)
        ));
    }
    for step in &discovered.trace {
        text.push_str(&format!(
            "trace step={} witness={} selected={} facts_after={} retained={}\n",
            step.step,
            step.witness.render(),
            step.selected
                .as_ref()
                .map(|r| r.class.to_string())
                .unwrap_or_else(|| "none".to_string()),
            step.facts_after,
            step.retained_after_minimisation
        ));
        for evaluation in &step.evaluations {
            let outcome = match &evaluation.outcome {
                CandidateOutcome::Adopted { .. } => "adopted".to_string(),
                CandidateOutcome::NotSelected { .. } => "not_selected".to_string(),
                CandidateOutcome::Refused(refusal) => format!("refused({refusal})"),
            };
            text.push_str(&format!(
                "  eval candidate={} class={} render={} dot={} outcome={}\n",
                evaluation.candidate_index,
                evaluation.class,
                evaluation.candidate.render(),
                evaluation
                    .obstruction_dot
                    .as_ref()
                    .map(render_fraction)
                    .unwrap_or_else(|| "none".to_string()),
                outcome
            ));
        }
    }
    for disposition in &discovered.candidate_dispositions {
        let status = match &disposition.status {
            CandidateStatus::Adopted { relationship_index } => {
                format!("adopted({relationship_index})")
            }
            CandidateStatus::AdoptedRemovedByMinimisation { step } => {
                format!("adopted_removed_by_minimisation({step})")
            }
            CandidateStatus::NotSelected { obstruction_dot } => {
                format!("not_selected(dot={})", render_fraction(obstruction_dot))
            }
            CandidateStatus::Refused(refusal) => format!("refused({refusal})"),
        };
        text.push_str(&format!(
            "disposition candidate={} class={} status={}\n",
            disposition.candidate_index, disposition.class, status
        ));
    }
    text.push_str(&format!(
        "canonical_transition_fingerprint={}\n",
        emission.transition.fingerprint()
    ));
    text.push_str(&format!(
        "canonical_relation_fingerprint={}\n",
        emission.relations.fingerprint()
    ));
    text.push_str(&format!(
        "canonical_emission_fingerprint={}\n",
        emission.fingerprint()
    ));
    let digest = sha256::hex(text.as_bytes());
    println!("{text}report_canonical_sha256={digest}");
    assert_eq!(
        digest, "736d355a351c7548bef4771a132b37b098e95fb218c4b6d3b13d96265f4eca44",
        "update the digest only after reviewing the deterministic report"
    );
}

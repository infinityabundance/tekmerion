//! T11.40.5 / T11.40.6: representation provenance and typed constructors.
//!
//! These tests check that a constructed relation carries a *checkable* link to
//! its decoded original, that the remainder's provenance is machine-readable,
//! and that the domain-partition conclusion is only produced when its
//! non-overlap side condition is supplied.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, decoded_madd_relations, discover_domain_partition, sum_over_bound,
    Arch, BasePoly, BodyComposition, Constructor, Derivation, DerivationRecord, LinearEquation,
    LoopBound, MemoryPartition, NonOverlapCertificate, OuterLoopContract, Quantity, RemainderGhost,
    RemainderSplit,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;

/// A partition of `x1[0..P]` at the outer index `x9`.
fn partition() -> MemoryPartition {
    MemoryPartition::new("x1", "P", "x9")
}

/// `Z' - Z - W·z'_k + W·z_k = 0`, built from the typed partition accessors.
fn whole_array_difference(partition: &MemoryPartition) -> LinearEquation {
    let mut expected = LinearEquation::zero();
    expected.add_term(partition.whole(true), BasePoly::constant(1));
    expected.add_term(partition.whole(false), BasePoly::constant(-1));
    expected.add_term(partition.term(true), BasePoly::constant(-1));
    expected.add_term(partition.term(false), BasePoly::constant(1));
    expected
}

/// The real `madd` slice, decoded from `llvm-objdump -d` (the same fixture the
/// arithmetic tests use).  The inner loop accumulates product diagonals; the
/// outer counter `X9` indexes the destination.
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

/// T11.40.5.1: the constructed `madd` relations are checked against the decoded
/// originals on the real slice, not only on a synthetic pair.  If the
/// substitution does not reproduce them, the test reports the recorded reason.
#[test]
fn the_real_madd_relations_carry_a_checked_derivation() {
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
        .expect("the outer contract is decoded");
    let outer = compose_outer(&summation, &contract).expect("the inner summary composes");
    let relations =
        decoded_madd_relations(&outer, &summation).expect("the madd relations are recovered");

    eprintln!("madd derivation: {:?}", relations.derivation);
    assert!(
        relations.derivation.step_check.is_ok(),
        "step check: {:?}",
        relations.derivation.step_check
    );
    assert!(
        relations.derivation.inner_check.is_ok(),
        "inner check: {:?}",
        relations.derivation.inner_check
    );
    assert!(
        relations.derivation.carrier_check.is_ok(),
        "carrier check: {:?}",
        relations.derivation.carrier_check
    );
    assert_eq!(
        relations.derivation.construction,
        Derivation::Discovered,
        "the real madd relations must be derived, not reconstructed"
    );
}

#[test]
fn the_domain_partition_concludes_the_whole_array_difference() {
    let partition = partition();
    let certificate = NonOverlapCertificate {
        written: "x9".to_string(),
        bound: "P".to_string(),
        distinct: vec!["x8".to_string(), "x10".to_string()],
    };
    let discovery = discover_domain_partition(partition.clone(), "x9", Some(&certificate));

    assert_eq!(discovery.construction, Derivation::Discovered);
    let conclusion = discovery
        .conclusion
        .as_ref()
        .expect("a valid certificate produces the conclusion");
    let expected = whole_array_difference(&partition);
    assert!(
        conclusion.same_as(&expected),
        "the conclusion must be exactly Z' - Z - W*z'_k + W*z_k = 0"
    );

    // The four terms carry the exact coefficients the conclusion claims.
    assert_eq!(
        conclusion.coefficient(&partition.whole(true)),
        Some(&BasePoly::constant(1))
    );
    assert_eq!(
        conclusion.coefficient(&partition.whole(false)),
        Some(&BasePoly::constant(-1))
    );
    assert_eq!(
        conclusion.coefficient(&partition.term(true)),
        Some(&BasePoly::constant(-1))
    );
    assert_eq!(
        conclusion.coefficient(&partition.term(false)),
        Some(&BasePoly::constant(1))
    );

    // The preservation is a typed obligation, not a boolean.
    assert_eq!(discovery.preservation.bound, "P");
    assert_eq!(discovery.preservation.written, "x9");
    assert!(discovery.preservation.statement().contains("j <> x9"));
}

#[test]
fn without_non_overlap_the_partition_is_unsupported() {
    let discovery = discover_domain_partition(partition(), "x9", None);
    assert!(
        matches!(discovery.construction, Derivation::Unsupported(_)),
        "no certificate must be Unsupported, got {:?}",
        discovery.construction
    );
    assert!(
        discovery.conclusion.is_none(),
        "an unsupported discovery must not claim a conclusion"
    );
}

#[test]
fn a_frozen_value_needs_provenance() {
    let value = Quantity::value("x6");
    let without = Constructor::FrozenValue {
        value: value.clone(),
        frozen_from: "outer back edge".to_string(),
        provenance: None,
    };
    assert!(
        without.admissible().is_err(),
        "a freeze with no provenance must be refused"
    );

    let with = Constructor::FrozenValue {
        value,
        frozen_from: "outer back edge".to_string(),
        provenance: Some("the inner body writes only x6/x7/x8".to_string()),
    };
    assert!(
        with.admissible().is_ok(),
        "a freeze with a provenance is admissible"
    );
}

#[test]
fn the_four_constructors_have_distinct_admissible_rules() {
    let mut weighted_relation = LinearEquation::zero();
    weighted_relation.add_term(Quantity::value("P_k"), BasePoly::constant(1));
    let weighted = Constructor::WeightedSum {
        relation: weighted_relation,
        bound: "P".to_string(),
        weight: "x9".to_string(),
    };
    let domain = Constructor::DomainPartition {
        partition: partition(),
    };
    let frozen = Constructor::FrozenValue {
        value: Quantity::value("x6"),
        frozen_from: "outer back edge".to_string(),
        provenance: Some("region writes only x6/x7/x8".to_string()),
    };

    let mut generator = LinearEquation::zero();
    generator.add_term(Quantity::value("a"), BasePoly::constant(1));
    generator.add_term(Quantity::value("b"), BasePoly::constant(-1));
    let potential = Constructor::TransitionPotential {
        generator: generator.clone(),
        step: generator,
        coefficients: vec![BasePoly::constant(1), BasePoly::constant(1)],
    };

    let constructors = [weighted, domain, frozen, potential];
    let rules: Vec<&str> = constructors.iter().map(Constructor::rule).collect();
    for rule in &rules {
        assert!(!rule.is_empty(), "every constructor names a rule");
    }
    let mut unique = rules.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), constructors.len(), "rules must be distinct");

    for constructor in &constructors {
        assert!(
            constructor.admissible().is_ok(),
            "{} is admissible as documented",
            constructor.rule()
        );
    }
}

#[test]
fn a_transition_potential_replays_its_step() {
    let mut generator = LinearEquation::zero();
    generator.add_term(Quantity::value("a"), BasePoly::constant(1));
    generator.add_term(Quantity::value("b"), BasePoly::constant(-1));

    let correct = Constructor::TransitionPotential {
        generator: generator.clone(),
        step: generator.clone(),
        coefficients: vec![BasePoly::constant(1), BasePoly::constant(1)],
    };
    assert!(
        correct.check_step().is_ok(),
        "the exact combination replays: {:?}",
        correct.check_step()
    );

    // A deliberately wrong step -- the `b` coefficient doubled -- must be
    // rejected, not silently accepted.
    let mut wrong_step = LinearEquation::zero();
    wrong_step.add_term(Quantity::value("a"), BasePoly::constant(1));
    wrong_step.add_term(Quantity::value("b"), BasePoly::constant(-2));
    let wrong = Constructor::TransitionPotential {
        generator,
        step: wrong_step,
        coefficients: vec![BasePoly::constant(1), BasePoly::constant(1)],
    };
    let refused = wrong.check_step();
    assert!(refused.is_err(), "a wrong step must be rejected");
    assert!(
        refused.unwrap_err().contains("does not replay"),
        "the rejection must name the mismatch"
    );
}

#[test]
fn the_remainder_ghost_records_its_construction() {
    let partition = partition();
    let (term, complement) = partition.factor(false);
    let split = RemainderSplit {
        exponent: "x9".to_string(),
        array: "x1".to_string(),
        bound: "P".to_string(),
        deleted: "x9".to_string(),
        whole: partition.whole(false),
        term,
        complement,
        relation: LinearEquation::zero(),
    };

    let discovered = RemainderGhost::from_discovered(&split, "x1", "x9", "P", "s");
    assert_eq!(discovered.construction(), Derivation::Discovered);
    assert!(discovered.is_derived());

    let fallback = RemainderGhost::from_decoded("x1", "x9", "P", "s");
    assert_eq!(fallback.construction(), Derivation::Fallback);
    assert!(!fallback.is_derived());

    // The provenance change must not change the emitted text.
    assert_eq!(discovered.expression(), fallback.expression());
}

#[test]
fn a_relabelling_is_checked_and_a_wrong_one_is_recorded() {
    let mut decoded = LinearEquation::zero();
    decoded.add_term(Quantity::value("a"), BasePoly::constant(1));
    decoded.add_term(Quantity::value("b"), BasePoly::constant(-1));

    let mut step = LinearEquation::zero();
    step.add_term(Quantity::value("A"), BasePoly::constant(1));
    step.add_term(Quantity::value("B"), BasePoly::constant(-1));

    let empty = LinearEquation::zero();
    let correct_relabelling = vec![
        ("a".to_string(), "A".to_string()),
        ("b".to_string(), "B".to_string()),
    ];
    let correct = DerivationRecord::check(
        &decoded,
        &step,
        &decoded,
        &step,
        &step,
        &empty,
        correct_relabelling,
    );
    assert!(
        correct.step_check.is_ok(),
        "a correct relabelling must check: {:?}",
        correct.step_check
    );
    assert_eq!(correct.construction, Derivation::Discovered);

    let wrong_relabelling = vec![
        ("a".to_string(), "C".to_string()),
        ("b".to_string(), "B".to_string()),
    ];
    let wrong = DerivationRecord::check(
        &decoded,
        &step,
        &decoded,
        &step,
        &step,
        &empty,
        wrong_relabelling,
    );
    assert!(
        wrong.step_check.is_err(),
        "a wrong relabelling must not be accepted silently"
    );
    match wrong.construction {
        Derivation::Unchecked(reason) => assert!(
            reason.contains("step"),
            "the recorded reason names the failed check: {reason}"
        ),
        other => panic!("a wrong relabelling must be Unchecked, got {other:?}"),
    }
}

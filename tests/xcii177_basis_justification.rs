//! T11.38.5 / T11.38.4 — justified basis facts and the weighted recurrence.
//!
//! XCII.176 admitted the memory-sum partition as a *basis fact* and derived the
//! remainder splits (1)/(4); relation (5), the weighted recurrence
//! `S_{k+1} = S_k + B^k P_k`, stayed obstructed.  This file makes the admission
//! explicit instead of implicit:
//!
//! * every basis fact carries a [`Justification`] — a recorded definitional
//!   expansion, or a registered kernel lemma (`NSUM_APPEND_ONE`,
//!   `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`);
//! * `discover` **refuses** an unjustified fact (`UnjustifiedBasisFact`) instead
//!   of using it;
//! * the partial-sum extension is added to the admissible fact set, justified by
//!   `NSUM_APPEND_ONE`, so relation (5) is derived on the real decoded `madd`
//!   chain.
//!
//! No decomposition is hand-supplied: coefficients and outcomes come from
//! `discover`.  A candidate is a proposal; nothing here runs the kernel.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, discover_madd_remainder, render_relation, sum_over_bound,
    AdmissibleBasis, Arch, ArithmeticRelation, Base, BasePoly, BodyComposition, DiscoveryOutcome,
    ExactInverseTelescoper, IntermediateRelation, InverseRefusal, InverseTelescoper,
    LinearEquation, LocalEquation, LoopBound, MemoryPartition, OuterLoopContract, Quantity,
    SearchBudget, SemanticTransition, Summation, NSUM_APPEND_ONE_LEMMA,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn q(name: &str) -> Quantity {
    Quantity::value(name)
}

fn single(name: &str, coefficient: BasePoly) -> LinearEquation {
    let mut equation = LinearEquation::zero();
    equation.add_term(q(name), coefficient);
    equation
}

/// A unit-output transition `d@1 - d@0 - e = 0` with output `d@1`.  It is
/// admissible, and it leaves an unversioned target with zero defect so the
/// decomposition path runs.
fn unit_transition() -> SemanticTransition {
    let mut relation = LinearEquation::zero();
    relation.add_term(q("d@1"), BasePoly::constant(1));
    relation.add_term(q("d@0"), BasePoly::constant(-1));
    relation.add_term(q("e"), BasePoly::constant(-1));
    SemanticTransition::new(relation, vec![q("d@1")]).expect("d@1 has a unit coefficient")
}

fn replay(terms: &[IntermediateRelation]) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    for term in terms {
        relation = relation.add(&term.equation.scale(&term.coefficient));
    }
    relation
}

/// Extract `statement_sha256` for `id` from the registry text, if present.
fn registered_digest(registry: &str, id: &str) -> Option<String> {
    let marker = format!("\"id\": \"{id}\"");
    let start = registry.find(&marker)?;
    let rest = &registry[start + marker.len()..];
    let key = "\"statement_sha256\": \"";
    let at = rest.find(key)?;
    let after = &rest[at + key.len()..];
    let end = after.find('"')?;
    Some(after[..end].to_string())
}

// ---------------------------------------------------------------------------
// 1. An unjustified basis fact is refused
// ---------------------------------------------------------------------------

#[test]
fn an_unjustified_basis_fact_is_refused() {
    let tool = ExactInverseTelescoper::new();
    let transition = unit_transition();

    // The fact would span the target exactly if the run were allowed to use it.
    let fact = LocalEquation::unjustified("admitted remainder", single("e", BasePoly::constant(1)));
    let target = ArithmeticRelation::new(single("e", BasePoly::constant(1)), vec![fact]);

    // The detailed run returns the typed refusal, not a candidate.
    assert_eq!(
        tool.discover_detailed(
            &transition,
            &target,
            &AdmissibleBasis::empty(),
            &SearchBudget::default()
        ),
        Err(InverseRefusal::UnjustifiedBasisFact {
            label: "admitted remainder".to_string()
        }),
        "an unjustified fact is refused with a typed error"
    );
    // The trait refuses rather than silently using it.
    assert_eq!(
        tool.discover(
            &transition,
            &target,
            &AdmissibleBasis::empty(),
            &SearchBudget::default()
        ),
        DiscoveryOutcome::Unsupported,
        "`discover` must not use an unjustified fact"
    );

    // The *same* equation, once justified, is used: the refusal is about the
    // justification, not the shape of the fact.
    let justified = ArithmeticRelation::new(
        single("e", BasePoly::constant(1)),
        vec![LocalEquation::definitional(
            "admitted remainder",
            single("e", BasePoly::constant(1)),
            "e := e (recorded definitional expansion)",
        )],
    );
    match tool.discover(
        &transition,
        &justified,
        &AdmissibleBasis::empty(),
        &SearchBudget::default(),
    ) {
        DiscoveryOutcome::Candidate { decomposition, .. } => {
            assert_eq!(decomposition.len(), 1);
            assert_eq!(decomposition[0].coefficient, BasePoly::constant(1));
        }
        other => panic!("a justified fact must be usable, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 2. A definitional fact records its expansion
// ---------------------------------------------------------------------------

#[test]
fn a_definitional_fact_records_its_expansion() {
    let partition = MemoryPartition::new("z", "p", "i");
    let expansion = partition.definitional_expansion();
    assert!(
        expansion.contains("WeightedPartialSum") && expansion.contains("nsum"),
        "the expansion names the unfolding: {expansion}"
    );

    let fact = LocalEquation::definitional(
        "memory-sum partition",
        partition.identity(false),
        expansion.clone(),
    );
    assert_eq!(fact.justification().kind(), "definitional");
    assert_eq!(
        fact.justification().expansion(),
        Some(expansion.as_str()),
        "the recorded expansion is retrievable"
    );
    assert!(fact.justification().is_justified());
    assert_eq!(fact.justification().kernel_binding(), None);

    // The run uses the fact and carries its expansion into the decomposition.
    let target = ArithmeticRelation::new(partition.identity(false), vec![fact]);
    let outcome = ExactInverseTelescoper::new().discover(
        &unit_transition(),
        &target,
        &AdmissibleBasis::empty(),
        &SearchBudget::default(),
    );
    match outcome {
        DiscoveryOutcome::Candidate { decomposition, .. } => {
            assert_eq!(decomposition.len(), 1);
            assert_eq!(decomposition[0].label, "memory-sum partition");
            assert_eq!(
                decomposition[0].justification.expansion(),
                Some(expansion.as_str()),
                "the used term keeps the recorded expansion"
            );
            let combined = replay(&decomposition);
            assert!(
                combined.same_as(&partition.identity(false)),
                "the partition replays from its own fact"
            );
        }
        other => panic!("a definitional fact must be usable, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 3. A kernel-lemma fact cites the registered digest
// ---------------------------------------------------------------------------

#[test]
fn a_kernel_lemma_fact_cites_the_registered_digest() {
    let registry = include_str!("../research/axis-a/kernel-lemmas.json");
    let binding = NSUM_APPEND_ONE_LEMMA;
    assert_eq!(binding.id, "NSUM_APPEND_ONE");
    assert_eq!(
        registered_digest(registry, binding.id).as_deref(),
        Some(binding.statement_digest),
        "the cited digest is the one registered for `NSUM_APPEND_ONE`"
    );

    let fact = LocalEquation::kernel_lemma(
        "partial-sum extension",
        single("e", BasePoly::constant(1)),
        binding,
    );
    assert_eq!(fact.justification().kind(), "kernel-lemma");
    assert_eq!(fact.justification().kernel_binding(), Some(binding));
    assert_eq!(fact.justification().expansion(), None);

    // The run uses the fact and the decomposition records the citation.
    let target = ArithmeticRelation::new(single("e", BasePoly::constant(1)), vec![fact]);
    let outcome = ExactInverseTelescoper::new().discover(
        &unit_transition(),
        &target,
        &AdmissibleBasis::empty(),
        &SearchBudget::default(),
    );
    match outcome {
        DiscoveryOutcome::Candidate { decomposition, .. } => {
            assert_eq!(decomposition.len(), 1);
            assert_eq!(
                decomposition[0].justification.kernel_binding(),
                Some(binding),
                "the used term cites the registered lemma"
            );
            assert_eq!(decomposition[0].coefficient, BasePoly::constant(1));
        }
        other => panic!("a kernel-lemma fact must be usable, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// The real decoded ARM `bignum_madd` chain
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// 4. The partial-sum extension is derived from `NSUM_APPEND_ONE`
// ---------------------------------------------------------------------------

#[test]
fn the_partial_sum_extension_is_derived_from_nsum_append() {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs on the real decoded madd chain");

    let decomposition = match &discovery.weighted {
        DiscoveryOutcome::Candidate { decomposition, .. } => decomposition,
        other => panic!("relation (5) must be derived via the append law, got {other:?}"),
    };

    let extension = decomposition
        .iter()
        .find(|term| term.label.contains("partial-sum extension"))
        .expect("the partial-sum extension is a used term");
    assert_eq!(
        extension.coefficient,
        BasePoly::constant(1),
        "the extension is used with coefficient +1"
    );
    assert_eq!(
        extension.justification.kernel_binding(),
        Some(NSUM_APPEND_ONE_LEMMA),
        "the extension cites the registered `NSUM_APPEND_ONE` lemma"
    );

    // The discovered decomposition replays the target exactly.
    let combined = replay(decomposition);
    assert!(
        combined.same_as(&discovery.relations.weighted),
        "relation (5) replays: {} vs {}",
        render_relation(&combined, &[]),
        render_relation(&discovery.relations.weighted, &[])
    );
    println!(
        "S_{{k+1}} = S_k + B^k*P_k discovered from: {}",
        decomposition
            .iter()
            .map(|term| format!(
                "({})*[{}]",
                term.coefficient.render(Base::Symbol),
                term.label
            ))
            .collect::<Vec<_>>()
            .join(" + ")
    );
}

// ---------------------------------------------------------------------------
// 5. The madd decomposition is complete, or the obstruction is named
// ---------------------------------------------------------------------------

#[test]
fn the_madd_decomposition_is_complete_or_the_obstruction_is_named() {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs on the real decoded madd chain");

    let outcomes = [
        (
            "Z_k = B^k*z_k + R",
            &discovery.remainder,
            &discovery.relations.remainder_in,
        ),
        (
            "A = z'_k + B*C_{k+1}",
            &discovery.per_pass,
            &discovery.relations.carrier_out,
        ),
        (
            "Z_{k+1} = B^k*z'_k + R",
            &discovery.remainder_out,
            &discovery.relations.remainder_out,
        ),
        (
            "S_{k+1} = S_k + B^k*P_k",
            &discovery.weighted,
            &discovery.relations.weighted,
        ),
    ];

    let mut complete = true;
    for (label, outcome, target) in outcomes {
        match outcome {
            DiscoveryOutcome::Candidate { decomposition, .. } => {
                let combined = replay(decomposition);
                assert!(
                    combined.same_as(target),
                    "{label}: the discovered decomposition replays exactly: {} vs {}",
                    render_relation(&combined, &[]),
                    render_relation(target, &[])
                );
                println!(
                    "{label} derived from: {}",
                    decomposition
                        .iter()
                        .map(|term| format!(
                            "({})*[{}] ({})",
                            term.coefficient.render(Base::Symbol),
                            term.label,
                            term.justification.kind()
                        ))
                        .collect::<Vec<_>>()
                        .join(" + ")
                );
            }
            other => {
                complete = false;
                println!("{label}: not derived ({other:?})");
            }
        }
    }

    if complete {
        assert!(
            discovery.obstruction_summary().is_none(),
            "a complete derivation has no obstruction"
        );
    } else {
        // Honest alternative: name the first obstructed fact rather than claim
        // completeness.
        let summary = discovery
            .obstruction_summary()
            .expect("an incomplete derivation names the obstruction");
        println!("obstruction: {summary}");
        assert!(
            summary.contains("obstructed"),
            "the obstruction is named: {summary}"
        );
    }
}

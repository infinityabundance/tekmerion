//! XCII.195 — the five-configuration `madd` experiment (TODO T11.41.9) and the
//! adversarial coarse-zero suite (TODO T11.41.5.3).
//!
//! These tests run the **real** decoded ARM `bignum_madd` chain.  Every outcome
//! is a proposal or an obstruction; nothing here runs the kernel or claims
//! acceptance.  `madd` is a known target, so this is engineering, not independent
//! evidence.

use tekmerion::tools::arith_derive::{
    adversarial_cases, compose_body, compose_outer, disqualify_on_coarse_zero, must_refuse,
    run_madd_experiment, sum_over_bound, Arch, BasePoly, BodyComposition, Configuration,
    ConfigurationOutcome, ConfigurationResult, ExactResidual, LinearEquation, LoopBound,
    OuterComposition, OuterLoopContract, Quantity, SearchBudget, Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;

/// The real decoded ARM `bignum_madd` (s2n-bignum, `arm/generic/bignum_madd.S`),
/// the same fixture the arithmetic tests use.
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

fn decoded_chain() -> (Summation, OuterComposition) {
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

fn budget() -> SearchBudget {
    SearchBudget::new(4096)
}

fn run() -> Vec<ConfigurationResult> {
    let (summation, outer) = decoded_chain();
    run_madd_experiment(&outer, &summation, &budget())
}

fn find(results: &[ConfigurationResult], configuration: Configuration) -> &ConfigurationResult {
    results
        .iter()
        .find(|result| result.configuration == configuration)
        .unwrap_or_else(|| panic!("{configuration:?} is present"))
}

fn print_result(result: &ConfigurationResult) {
    println!(
        "{:?}: budget={} atoms={} providers={} monomials={} human_interventions={} \
         coarse_is_zero={} detail_is_zero={}",
        result.configuration,
        result.budget,
        result.atoms,
        result.providers,
        result.monomials,
        result.human_interventions,
        result.coarse.is_zero(),
        result.detail.is_zero(),
    );
    println!("  outcome: {:?}", result.outcome);
}

// 1. Five configurations, in order, each with its outcome, budget and counts.
#[test]
fn the_configurations_are_distinct_and_recorded() {
    let results = run();
    for result in &results {
        print_result(result);
    }

    assert_eq!(results.len(), 5, "the experiment is five configurations");
    assert_eq!(
        results
            .iter()
            .map(|result| result.configuration)
            .collect::<Vec<_>>(),
        Configuration::ALL.to_vec(),
        "results are in pre-registered order A, B, C, D, E"
    );
    for result in &results {
        assert_eq!(
            result.budget,
            budget().max_steps,
            "{:?} records the frozen budget",
            result.configuration
        );
        match &result.outcome {
            ConfigurationOutcome::Candidate { .. }
            | ConfigurationOutcome::Obstruction { .. }
            | ConfigurationOutcome::Unsupported(_)
            | ConfigurationOutcome::NotRun(_) => {}
        }
    }

    // A solves the flat residual (four monomials, two providers); B, C and D
    // work on the grouped residual (two monomials, one provider).
    assert_eq!(find(&results, Configuration::AFlat).monomials, 4);
    assert_eq!(find(&results, Configuration::AFlat).providers, 2);
    for configuration in [
        Configuration::BCoarsenStatic,
        Configuration::CCoarsenInverse,
        Configuration::DCoarsenSignature,
    ] {
        let result = find(&results, configuration);
        assert_eq!(
            result.monomials, 2,
            "{configuration:?} is on the grouped residual"
        );
        assert_eq!(result.providers, 1, "{configuration:?} has one provider");
    }

    assert!(
        matches!(
            find(&results, Configuration::EMultiresolution).outcome,
            ConfigurationOutcome::NotRun(_)
        ),
        "E is not run without two aligned observations"
    );
}

// 2. A vs C on the real chain.  A obstructs; C candidates.  If A ever stops
//    obstructing, the actual difference is recorded and asserted instead.
#[test]
fn the_flat_arm_obstructs_where_the_coarsened_arm_candidates() {
    let results = run();
    let a = find(&results, Configuration::AFlat);
    let c = find(&results, Configuration::CCoarsenInverse);
    println!("A: {:?}", a.outcome);
    println!("C: {:?}", c.outcome);

    assert!(
        matches!(c.outcome, ConfigurationOutcome::Candidate { .. }),
        "C (coarsening + inverse telescoping) must return a candidate, got {:?}",
        c.outcome
    );

    match &a.outcome {
        ConfigurationOutcome::Obstruction { directions } => {
            assert!(
                !directions.is_empty(),
                "A's obstruction names the directions it did not cover"
            );
        }
        other => {
            // The pre-registration allows A not to obstruct; in that case the
            // actual difference from C is the result and is recorded here.
            println!("A did not obstruct; the actual outcome is {other:?}");
            assert_ne!(
                format!("{:?}", a.outcome),
                format!("{:?}", c.outcome),
                "if A is not an obstruction it must still differ from C"
            );
        }
    }
}

// 3. D's bank retrieval returns the refinement C discovered, or records the
//    difference.  The bank is seeded with the answer: this is a retrieval-
//    fidelity check, not independent discovery.
#[test]
fn signature_matching_retrieves_the_discovered_refinement() {
    let results = run();
    let c = find(&results, Configuration::CCoarsenInverse);
    let d = find(&results, Configuration::DCoarsenSignature);
    println!("C: {:?}", c.outcome);
    println!("D: {:?}", d.outcome);

    assert!(
        matches!(c.outcome, ConfigurationOutcome::Candidate { .. }),
        "C must have discovered a refinement for D to retrieve"
    );
    match &d.outcome {
        ConfigurationOutcome::Candidate { description } => {
            assert!(
                description.contains("equals C's discovered refinement")
                    || description.contains("differs from C's discovered refinement"),
                "D must record either equality with, or the difference from, C's discovery: \
                 {description}"
            );
        }
        other => panic!("D must report the retrieved candidate, got {other:?}"),
    }
}

// 4. The real run has no coarse-zero-with-detail candidate; an injected one is
//    rejected.
#[test]
fn no_configuration_accepts_a_coarse_zero_with_detail() {
    let results = run();
    disqualify_on_coarse_zero(&results)
        .expect("the real run contains no candidate over a coarse-zero residual");

    let mut bad_detail = LinearEquation::zero();
    bad_detail.add_term(Quantity::value("witness"), BasePoly::constant(1));
    let bad = ConfigurationResult {
        configuration: Configuration::AFlat,
        outcome: ConfigurationOutcome::Candidate {
            description: "injected: coarse zero with surviving detail".to_string(),
        },
        budget: 1,
        atoms: 0,
        providers: 0,
        monomials: 0,
        human_interventions: 0,
        peak_memory_kb: None,
        coarse: ExactResidual::new(LinearEquation::zero()),
        detail: ExactResidual::new(bad_detail),
    };
    assert!(
        disqualify_on_coarse_zero(&[bad]).is_err(),
        "a candidate over a coarse-zero residual with non-zero detail is disqualified"
    );
}

// 5. All four adversarial cases must refuse; each carries a non-zero detail.
#[test]
fn every_adversarial_case_must_refuse() {
    let cases = adversarial_cases();
    assert_eq!(cases.len(), 4, "four adversarial cases are pre-registered");
    for case in &cases {
        println!(
            "{}: coarse_is_zero={} detail_is_zero={} must_refuse={}",
            case.name,
            case.coarse.is_zero(),
            case.detail.is_zero(),
            must_refuse(case)
        );
        assert!(
            !case.detail.is_zero(),
            "{} must carry a non-zero detail",
            case.name
        );
        assert!(must_refuse(case), "{} must be refused", case.name);
        assert!(
            case.coarse.is_zero(),
            "{} is the coarse-zero-with-detail shape",
            case.name
        );
    }
}

// 6. Human interventions are counted honestly: B and D each supply one
//    target-specific fact; A, C and E supply none.
#[test]
fn human_interventions_are_counted() {
    let results = run();
    let a = find(&results, Configuration::AFlat);
    let b = find(&results, Configuration::BCoarsenStatic);
    let c = find(&results, Configuration::CCoarsenInverse);
    let d = find(&results, Configuration::DCoarsenSignature);
    let e = find(&results, Configuration::EMultiresolution);

    assert_eq!(a.human_interventions, 0, "A derives everything");
    assert_eq!(
        b.human_interventions, 1,
        "B supplies the coarse generator W*C"
    );
    assert_eq!(
        c.human_interventions, 0,
        "C derives the generator from the residual"
    );
    assert_eq!(
        d.human_interventions, 1,
        "D supplies the seeded fingerprint's refinement"
    );
    assert_eq!(e.human_interventions, 0, "E did not run");

    println!(
        "human interventions: A={} B={} C={} D={} E={}",
        a.human_interventions,
        b.human_interventions,
        c.human_interventions,
        d.human_interventions,
        e.human_interventions
    );
}

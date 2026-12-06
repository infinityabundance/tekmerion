//! XCII.194 — the coarse destination partition and the coarse conservation
//! assembly (TODO T11.41.8.1–T11.41.8.5, T11.41.1.4).
//!
//! These tests exercise the Rust discovery surface on the **real** decoded ARM
//! `bignum_madd` chain.  A [`DestinationPartition`] and a [`CoarseAssembly`] are
//! candidates, not kernel results; nothing here runs the kernel or claims
//! closure.

use tekmerion::tools::arith_derive::{
    assemble_coarse_conservation, carry_chain_signature, compose_body, compose_outer,
    decoded_madd_relations, destination_partition, lift_step, madd_residual_forms,
    measure_madd_levels, sum_over_bound, Arch, Arrays, Base, BasePoly, BodyComposition,
    CoarseGraph, CoarseningStep, EvidenceStatus, Expr, InitialCarry, LiftRefusal, LinearEquation,
    LoopBound, MaddRelations, MathematicalStructure, Monomial, OuterLoopContract, StepEquation,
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

/// Recover the `madd` relations from the decoded composition.
fn decoded_relations() -> MaddRelations {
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
    decoded_madd_relations(&outer, &summation).expect("the madd relations are recovered")
}

fn step(mnemonic: &str, operands: &[&str]) -> Step {
    Step::new(
        1,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    )
}

// 1. T11.41.8.1 — the destination partition is one coarse object with the five
//    interface fields, and its whole-array update is
//    `Z' - Z - B^k*z'_k + B^k*z_k = 0`.
#[test]
fn the_destination_partition_has_the_five_interface_fields() {
    let relations = decoded_relations();
    let mut graph = CoarseGraph::new();
    let destination = destination_partition(&relations, &mut graph);

    // The update is exactly the difference of the two whole-array sums.
    let partition = &relations.partition;
    let mut expected = LinearEquation::zero();
    expected.add_term(partition.whole(true), BasePoly::constant(1));
    expected.add_term(partition.whole(false), BasePoly::constant(-1));
    expected.add_term(partition.term(true), BasePoly::constant(-1));
    expected.add_term(partition.term(false), BasePoly::constant(1));
    assert!(
        destination.whole_array_update.same_as(&expected),
        "the whole-array update must be Z' - Z - B^k*z'_k + B^k*z_k = 0"
    );

    // The node exists, is a memory partition, and is definitional.
    let node = graph
        .get(destination.node)
        .expect("the destination node is in the graph");
    assert_eq!(node.kind, MathematicalStructure::MemoryPartition);
    assert_eq!(node.evidence, EvidenceStatus::Definitional);
    assert!(graph.is_acyclic(), "the coarse graph stays a DAG");

    // The five interface fields are all populated.
    let interface = &node.interface;
    assert_eq!(interface.affected.len(), 1, "affected limb");
    assert_eq!(interface.unaffected.len(), 1, "unaffected region");
    assert!(interface.weight.is_some(), "positional weight");
    assert!(interface.obligation.is_some(), "preservation obligation");
    assert!(interface.update.is_some(), "whole-array update");
    assert!(
        interface
            .weight
            .as_deref()
            .is_some_and(|weight| weight.contains("2 EXP (64 * x9)")),
        "the positional weight is B^k = 2 EXP (64 * x9): {:?}",
        interface.weight
    );
    assert!(
        interface
            .obligation
            .as_deref()
            .is_some_and(|statement| statement.contains("j <>")),
        "the preservation obligation names the preserved indices: {:?}",
        interface.obligation
    );

    // The typed preservation obligation matches the decoded plan.
    assert_eq!(destination.preservation.array, relations.store_base);
    assert_eq!(destination.preservation.bound, relations.array_extent);
    assert_eq!(destination.preservation.written, relations.outer_index);
    println!(
        "interface: affected={:?} weight={:?} update={:?}",
        interface.affected, interface.weight, interface.update
    );
}

// 2. T11.41.8.3 — the coarse assembly replays exactly on the real decoded chain.
#[test]
fn the_coarse_assembly_replays_exactly() {
    let relations = decoded_relations();
    let assembly = assemble_coarse_conservation(&relations)
        .expect("the coarse conservation law is derivable from the decoded chain");
    assembly
        .check()
        .expect("the exact combination frame + B^k*per-pass - weighted equals the target");
    let order: Vec<Monomial> = assembly
        .target
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.clone())
        .collect();
    println!(
        "coarse target: {}",
        assembly.target.render_monomials_with(Base::Symbol, &order)
    );
}

// 3. T11.41.8.2/.5 — the residual shrinks from four monomials to two.
#[test]
fn the_residual_shrinks_from_four_monomials_to_two() {
    let relations = decoded_relations();
    let levels = match measure_madd_levels(&relations) {
        Ok(levels) => levels,
        Err(reason) => panic!("the residual did not shrink as expected: {reason}"),
    };
    let flat = levels
        .iter()
        .find(|measurement| measurement.level == CoarseningStep::Flat)
        .expect("the flat level is measured");
    let grouped = levels
        .iter()
        .find(|measurement| measurement.level == CoarseningStep::GroupCarriers)
        .expect("the grouped level is measured");

    assert_eq!(flat.monomials, 4, "four monomials at the flat level");
    assert_eq!(
        grouped.monomials, 2,
        "two monomials after grouping carriers"
    );
    // The atoms also collapse: {W, X6, X7, X6', X7'} -> {W, C, C'}.
    assert_eq!(flat.atoms, 5);
    assert_eq!(grouped.atoms, 3);
    let (flat_form, grouped_form) =
        madd_residual_forms(&relations).expect("the residual forms are produced");
    println!("flat = {flat:?}, grouped = {grouped:?}");
    println!("flat residual: {flat_form}");
    println!("grouped residual: {grouped_form}");
}

// 4. T11.41.8.2 — one `W*C` generator replaces the two providers `W*X6`,
//    `B*W*X7`.
#[test]
fn one_generator_replaces_two() {
    let relations = decoded_relations();
    let levels = measure_madd_levels(&relations).expect("the madd levels are measured");
    let flat = levels
        .iter()
        .find(|measurement| measurement.level == CoarseningStep::Flat)
        .expect("flat");
    let grouped = levels
        .iter()
        .find(|measurement| measurement.level == CoarseningStep::GroupCarriers)
        .expect("grouped");

    assert_eq!(
        flat.providers, 2,
        "the flat residual has two generator providers (W*X6 and B*W*X7)"
    );
    assert_eq!(
        grouped.providers, 1,
        "the coarse residual has one generator (W*C)"
    );
    assert_eq!(
        flat.providers,
        grouped.providers * 2,
        "one generator replaces two"
    );
    println!(
        "providers: flat={} (over {} monomials), grouped={} (over {} monomials)",
        flat.providers, flat.monomials, grouped.providers, grouped.monomials
    );
}

// 5. T11.41.1.4 — ARM `adcs` and x86 `adc` share the coarse carry signature but
//    not the fine equations.
#[test]
fn arm_adcs_and_x86_adc_share_the_coarse_carry_signature_but_not_the_fine_equations() {
    let arm_steps = vec![step("adcs", &["x4", "x4", "x8"])];
    let x86_steps = vec![step("adc", &["rcx", "r9"])];

    let arm_coarse = carry_chain_signature(Arch::Arm, &arm_steps).expect("the ARM adcs step lifts");
    let x86_coarse = carry_chain_signature(Arch::X86, &x86_steps).expect("the x86 adc step lifts");
    assert_eq!(
        arm_coarse, x86_coarse,
        "the coarse carry signature is ISA-neutral"
    );

    let fine = |equation: &StepEquation| {
        format!(
            "{:?}:{}={}+{};carry_in={:?};carry_out={:?}",
            equation.arch,
            equation.result,
            equation.left,
            equation.right,
            equation.carry_in,
            equation.carry_out
        )
    };
    let arm_fine = fine(&lift_step(Arch::Arm, &arm_steps).expect("arm lifts"));
    let x86_fine = fine(&lift_step(Arch::X86, &x86_steps).expect("x86 lifts"));
    assert_ne!(
        arm_fine, x86_fine,
        "the fine equations name different registers and ISAs"
    );
    println!("coarse: {arm_coarse}\narm fine: {arm_fine}\nx86 fine: {x86_fine}");
}

// 6. T11.41.8.4 — the family table reports `derived` / `refused` / `not
//    available` without a coverage claim.  The `derived` rows are re-derived
//    here rather than asserted into the table.
#[test]
fn the_family_table_reports_derived_or_refused_without_coverage_claims() {
    #[derive(Debug, PartialEq, Eq)]
    enum Outcome {
        Derived,
        Refused(String),
        NotAvailable(String),
    }
    struct Row {
        family: &'static str,
        outcome: Outcome,
    }

    // madd is derived: prove it by assembling and replaying the conservation.
    let relations = decoded_relations();
    assemble_coarse_conservation(&relations)
        .expect("madd is derived")
        .check()
        .expect("madd replays");

    // add is derived by forward telescoping (`StepEquation::sum`), not by the
    // outer/inner coarsening.  A single carry-threading add lifts and sums.
    let add = lift_step(Arch::Arm, &[step("adcs", &["x4", "x4", "x8"])])
        .expect("the one-word carry add lifts");
    let invariant = add.sum(
        InitialCarry::Unestablished,
        Expr::var("i"),
        &Arrays {
            a: "a",
            b: "b",
            z: "z",
        },
    );
    assert!(
        !invariant.lhs.is_empty() && !invariant.rhs.is_empty(),
        "the forward telescope produces the add invariant"
    );

    // A column-wise multiply body has two independent carry writers, so the
    // single-step lifter refuses it.  Record the exact refusal rather than
    // fabricating a signature.
    let column_wise = vec![
        step("adcs", &["x6", "x6", "x13"]),
        step("adcs", &["x7", "x7", "x11"]),
    ];
    let mul_refusal = match lift_step(Arch::Arm, &column_wise) {
        Err(LiftRefusal::AmbiguousCarryWriter { candidates }) => {
            assert_eq!(candidates, 2);
            "the column-wise body has two independent carry-threading steps, so no single \
             stored value is determined (LiftRefusal::AmbiguousCarryWriter)"
                .to_string()
        }
        Ok(_) => panic!("a two-writer column-wise body must be refused, not lifted"),
        Err(other) => panic!("expected AmbiguousCarryWriter, got {other:?}"),
    };

    let table = vec![
        Row {
            family: "add loop (one-word carry)",
            outcome: Outcome::Derived,
        },
        Row {
            family: "madd",
            outcome: Outcome::Derived,
        },
        Row {
            family: "cmadd",
            outcome: Outcome::NotAvailable(
                "no decoded cmadd instruction slice exists in the tree".to_string(),
            ),
        },
        Row {
            family: "column-wise mul",
            outcome: Outcome::Refused(mul_refusal),
        },
        Row {
            family: "Montgomery reduction",
            outcome: Outcome::NotAvailable(
                "only provenance proof/answer text exists; no decoded instruction slice and no \
                 coarsening path in arith_derive"
                    .to_string(),
            ),
        },
    ];

    // Only the families that were actually derived are claimed.
    let derived: Vec<&str> = table
        .iter()
        .filter(|row| matches!(row.outcome, Outcome::Derived))
        .map(|row| row.family)
        .collect();
    assert_eq!(
        derived,
        vec!["add loop (one-word carry)", "madd"],
        "only the families actually derived are claimed"
    );

    // Every non-derived row carries a nonempty, exact reason.
    for row in &table {
        match &row.outcome {
            Outcome::Derived => {}
            Outcome::Refused(reason) | Outcome::NotAvailable(reason) => {
                assert!(
                    !reason.is_empty(),
                    "the `{}` row must name its reason",
                    row.family
                );
            }
        }
    }
    // `cmadd` and Montgomery must not be claimed as derived (no coverage).
    for family in ["cmadd", "Montgomery reduction"] {
        let row = table.iter().find(|row| row.family == family).expect("row");
        assert!(
            matches!(row.outcome, Outcome::NotAvailable(_)),
            "{family} has no decoded chain and must be `not available`"
        );
    }
    println!(
        "family table: {table:?}",
        table = table
            .iter()
            .map(|r| (r.family, &r.outcome))
            .collect::<Vec<_>>()
    );
}

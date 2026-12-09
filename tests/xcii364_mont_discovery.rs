//! XCII.364 — weighted-sum ghosts, positional folds, and the Montgomery
//! discovery attempt (T11.56.3.2 / T11.58.5.4).
//!
//! This file does three things, and keeps them apart:
//!
//! 1. It exercises the new generic [`WeightedSumGhost`] on a **real decoded**
//!    routine with the weighted structure (`madd`'s running sum
//!    `S_{k+1} = S_k + B^k P_k`), proving the mechanism is not Montgomery-only.
//! 2. It decodes the exposed analogue `arm.bignum_montredc`, certifies the inner
//!    loop's bound from the decoded region, and applies the new positional-fold
//!    rule [`sum_weighted_fold_composition`]: the store/reload pair is summed
//!    positionally and the ratio-`B` carry telescopes geometrically, producing
//!    the `MONT_FOLD_N` shape from the decoded roles.
//! 3. It records the remaining outer-invariant gap. No hand-encoded invariant is
//!    presented as discovery: the only invariant text printed here is built from
//!    the *parameterised* accumulator helper, on a **constructed** residual, and
//!    is labelled as such.

use tekmerion::tools::arith_derive::{
    align_weighted_boundaries, assemble_potential, assemble_potential_with_orientation,
    classify_factor, close_top_carry, complete_successor, compose_body, compose_outer,
    compose_outer_fold, conditional_source_block, eliminate_inner_exit, exit_version,
    factor_positional_products, guarded_source_prefix, loop_carried_frame, multiplier_invariance,
    positional_correspondence, scoped_power_for, select_boundary_shape, shift_frame,
    sum_outer_weighted, sum_over_bound, sum_weighted_fold_composition, telescope_completed,
    telescope_loop_carried, top_word_store, weighted_shift_invariant,
    weighted_sum_invariant_with_coefficient, Arch, Base, BasePoly, BodyComposition, BoundDirection,
    BoundaryShape, CertificationLevel, ExponentialGhost, FactorClass, LinearEquation, LoopBound,
    LoopInvariance, MemoryRole, Monomial, OuterLoopContract, ParameterKind, PotentialOrientation,
    PotentialRefusal, Quantity, RegionDefinitions, SummationRefusal, SymbolicWeight,
    TopCarryRefusal, WeightedSumGhost, NSUM_LMUL_WEIGHTED,
};
use tekmerion::tools::arith_derive::{
    guarded_source_is_zero_when_taken, telescope_check, weighted_transport_contribution,
    CertificateEquation, CertificateError, CertificateTerm, CombinedAccumulator, CombinedPass,
    Derivation, DiscoveryLabel, EntryCancellation, InversePrecondition, MachineCertification,
    MachineTransitionRefusal, ProductTerm, SymbolicTransportVerdict, MONT_ENTRY_CARRY,
    MONT_INVERSE_PRECONDITION,
};
use tekmerion::tools::arith_derive::{introduce_weighted_sum, weighted_sum_invariant};
use tekmerion::tools::arith_derive::{montgomery_top_carry, RangeAnswer, RefusalKind};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::{disassemble, parse_disassembly};

// ---------------------------------------------------------------------------
// The exposed analogue's step stream (transcribed from the object disassembly)
// ---------------------------------------------------------------------------

fn montredc_steps() -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    let mut push = |i: usize, a: i64, m: &str, o: &[&str]| {
        steps.push(Step {
            index: i,
            mnemonic: m.to_string(),
            operands: o.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address: a,
        });
    };
    push(1, 0x0, "cbz", &["x0", "0x150 <end>"]);
    push(2, 0x4, "ldr", &["x13", "[x4]"]);
    push(3, 0x8, "lsl", &["x6", "x13", "#0x2"]);
    push(4, 0xc, "sub", &["x6", "x13", "x6"]);
    push(5, 0x10, "eor", &["x6", "x6", "#0x2"]);
    push(6, 0x14, "mov", &["x7", "#0x1"]);
    push(7, 0x18, "madd", &["x7", "x13", "x6", "x7"]);
    push(8, 0x1c, "mul", &["x8", "x7", "x7"]);
    push(9, 0x20, "madd", &["x6", "x7", "x6", "x6"]);
    push(10, 0x24, "mul", &["x7", "x8", "x8"]);
    push(11, 0x28, "madd", &["x6", "x8", "x6", "x6"]);
    push(12, 0x2c, "mul", &["x8", "x7", "x7"]);
    push(13, 0x30, "madd", &["x6", "x7", "x6", "x6"]);
    push(14, 0x34, "madd", &["x6", "x8", "x6", "x6"]);
    push(15, 0x38, "cmp", &["x2", "x0"]);
    push(16, 0x3c, "csel", &["x8", "x0", "x2", "hs"]);
    push(17, 0x40, "mov", &["x7", "xzr"]);
    push(18, 0x44, "cbz", &["x8", "0x64 <padloop>"]);
    push(19, 0x48, "ldr", &["x13", "[x3, x7, lsl #3]"]);
    push(20, 0x4c, "str", &["x13", "[x1, x7, lsl #3]"]);
    push(21, 0x50, "add", &["x7", "x7", "#0x1"]);
    push(22, 0x54, "cmp", &["x7", "x8"]);
    push(23, 0x58, "b.lo", &["0x48 <copyloop>"]);
    push(24, 0x5c, "cmp", &["x7", "x0"]);
    push(25, 0x60, "b.hs", &["0x74 <initialized>"]);
    push(26, 0x64, "str", &["xzr", "[x1, x7, lsl #3]"]);
    push(27, 0x68, "add", &["x7", "x7", "#0x1"]);
    push(28, 0x6c, "cmp", &["x7", "x0"]);
    push(29, 0x70, "b.lo", &["0x64 <padloop>"]);
    push(30, 0x74, "mov", &["x14", "xzr"]);
    push(31, 0x78, "cbz", &["x5", "0x108 <corrective>"]);
    push(32, 0x7c, "mov", &["x7", "xzr"]);
    push(33, 0x80, "ldr", &["x11", "[x1]"]);
    push(34, 0x84, "mul", &["x9", "x11", "x6"]);
    push(35, 0x88, "ldr", &["x13", "[x4]"]);
    push(36, 0x8c, "mul", &["x12", "x9", "x13"]);
    push(37, 0x90, "umulh", &["x10", "x9", "x13"]);
    push(38, 0x94, "adds", &["x11", "x11", "x12"]);
    push(39, 0x98, "mov", &["x8", "#0x1"]);
    push(40, 0x9c, "sub", &["x13", "x0", "#0x1"]);
    push(41, 0xa0, "cbz", &["x13", "0xd4 <montend>"]);
    push(42, 0xa4, "ldr", &["x13", "[x4, x8, lsl #3]"]);
    push(43, 0xa8, "ldr", &["x11", "[x1, x8, lsl #3]"]);
    push(44, 0xac, "mul", &["x12", "x9", "x13"]);
    push(45, 0xb0, "adcs", &["x11", "x11", "x10"]);
    push(46, 0xb4, "umulh", &["x10", "x9", "x13"]);
    push(47, 0xb8, "adc", &["x10", "x10", "xzr"]);
    push(48, 0xbc, "adds", &["x11", "x11", "x12"]);
    push(49, 0xc0, "sub", &["x12", "x8", "#0x1"]);
    push(50, 0xc4, "str", &["x11", "[x1, x12, lsl #3]"]);
    push(51, 0xc8, "add", &["x8", "x8", "#0x1"]);
    push(52, 0xcc, "sub", &["x13", "x8", "x0"]);
    push(53, 0xd0, "cbnz", &["x13", "0xa4 <montloop>"]);
    push(54, 0xd4, "adcs", &["x10", "x10", "x14"]);
    push(55, 0xd8, "adc", &["x14", "xzr", "xzr"]);
    push(56, 0xdc, "add", &["x8", "x8", "x7"]);
    push(57, 0xe0, "cmp", &["x8", "x2"]);
    push(58, 0xe4, "b.hs", &["0xf4 <offtheend>"]);
    push(59, 0xe8, "ldr", &["x13", "[x3, x8, lsl #3]"]);
    push(60, 0xec, "adds", &["x10", "x10", "x13"]);
    push(61, 0xf0, "adc", &["x14", "x14", "xzr"]);
    push(62, 0xf4, "sub", &["x8", "x0", "#0x1"]);
    push(63, 0xf8, "str", &["x10", "[x1, x8, lsl #3]"]);
    push(64, 0xfc, "add", &["x7", "x7", "#0x1"]);
    push(65, 0x100, "cmp", &["x7", "x5"]);
    push(66, 0x104, "b.lo", &["0x80 <outerloop>"]);
    push(67, 0x108, "negs", &["x8", "xzr"]);
    push(68, 0x10c, "ldr", &["x13", "[x1, x8, lsl #3]"]);
    push(69, 0x110, "ldr", &["x11", "[x4, x8, lsl #3]"]);
    push(70, 0x114, "sbcs", &["xzr", "x13", "x11"]);
    push(71, 0x118, "add", &["x8", "x8", "#0x1"]);
    push(72, 0x11c, "sub", &["x13", "x8", "x0"]);
    push(73, 0x120, "cbnz", &["x13", "0x10c <cmploop>"]);
    push(74, 0x124, "sbcs", &["xzr", "x14", "xzr"]);
    push(75, 0x128, "csetm", &["x14", "hs"]);
    push(76, 0x12c, "negs", &["x8", "xzr"]);
    push(77, 0x130, "ldr", &["x13", "[x1, x8, lsl #3]"]);
    push(78, 0x134, "ldr", &["x11", "[x4, x8, lsl #3]"]);
    push(79, 0x138, "and", &["x11", "x11", "x14"]);
    push(80, 0x13c, "sbcs", &["x13", "x13", "x11"]);
    push(81, 0x140, "str", &["x13", "[x1, x8, lsl #3]"]);
    push(82, 0x144, "add", &["x8", "x8", "#0x1"]);
    push(83, 0x148, "sub", &["x13", "x8", "x0"]);
    push(84, 0x14c, "cbnz", &["x13", "0x130 <corrloop>"]);
    push(85, 0x150, "ret", &[]);
    steps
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

// ---------------------------------------------------------------------------
// 1. The capability on a real decoded weighted recurrence: madd's running sum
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

fn decoded_madd() -> (
    tekmerion::tools::arith_derive::Summation,
    tekmerion::tools::arith_derive::OuterComposition,
) {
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

// The weighted-sum ghost is triggerable from the *decoded* madd chain: the index
// is the decoded outer counter, the atom is the decoded inner contribution and
// the definition is the positional sum. This is the generality claim: the
// mechanism is not Montgomery-specific.
#[test]
fn the_weighted_sum_ghost_applies_to_the_real_decoded_madd_chain() {
    let (summation, outer) = decoded_madd();
    let relations = tekmerion::tools::arith_derive::decoded_madd_relations(&outer, &summation)
        .expect("the decoded madd chain determines its relations");
    let ghost = WeightedSumGhost::for_decoded(
        &relations.outer_index,
        &relations.inner_extent,
        relations.contribution.clone(),
    )
    .expect("the decoded index, bound and atom form a weighted-sum ghost");

    assert_eq!(ghost.index(), relations.outer_index);
    assert_eq!(ghost.bound(), relations.inner_extent);
    assert_eq!(ghost.atom(), &relations.contribution);
    let definition = ghost.definition();
    assert_eq!(
        definition.coefficient(&ghost.quantity()),
        Some(&BasePoly::constant(1))
    );
    let text = ghost.sum_term().render();
    assert!(
        text.contains("2 EXP (64 *") && text.contains("nsum"),
        "the definition is the typed positional sum: {text}"
    );
    println!(
        "madd weighted-sum ghost: index={} bound={} atom={}",
        ghost.index(),
        ghost.bound(),
        ghost.atom().render()
    );
    println!("madd Q definition: {text}");
}

// ---------------------------------------------------------------------------
// 2. The Montgomery attempt on the exposed analogue
// ---------------------------------------------------------------------------

#[test]
fn the_montredc_plan_decodes_and_names_the_weighted_structure() {
    let steps = montredc_steps();
    let plan = tekmerion::tools::arith_derive::decode_montredc(&steps)
        .expect("the ARM montredc shape decodes");
    assert_eq!(plan.outer_counter, "X7");
    assert_eq!(plan.length, "X0");
    assert_eq!(plan.multiplier, "X9");
    assert_eq!(plan.carry, "X14");

    // Optional live-object confirmation (hermetic when `.bench` is absent).
    let path = tekmerion::tools::guard::repo_root()
        .join(".bench/s2n-bignum/arm/generic/bignum_montredc.o");
    if path.is_file() {
        let live = disassemble(&path, None, Some("arm")).expect("the object disassembles");
        let live_plan = tekmerion::tools::arith_derive::decode_montredc(&live)
            .expect("the live object decodes");
        assert_eq!(live_plan.outer_counter, plan.outer_counter);
        assert_eq!(live_plan.multiplier, plan.multiplier);
        println!("live object decoded: {:?}", live_plan);
    }

    // The weighted-sum ghost is representable over the decoded roles.
    let weight = ExponentialGhost::for_index_expression(&plan.outer_counter, 1)
        .expect("the decoded outer counter is a symbolic index");
    let atom = Quantity::value(&plan.multiplier);
    let ghost = WeightedSumGhost::for_decoded(&plan.outer_counter, &plan.length, atom.clone())
        .expect("the decoded index/bound/atom form a weighted-sum ghost");
    let step = ghost
        .step_relation(&weight)
        .expect("the weight index matches the ghost");
    println!(
        "decoded plan: outer={} bound={} multiplier={} carry={}",
        plan.outer_counter, plan.outer_bound, plan.multiplier, plan.carry
    );
    println!(
        "weighted-sum ghost definition: {}",
        ghost.sum_term().render()
    );
    println!("weighted-sum ghost step: {}", render(&step));
}

// The per-pass fold must come from the decoded recurrence. The existing
// composition accepts the inner body, but the bound decoder and the summation
// refuse: this is the precise structural gap.
#[test]
fn the_decoded_montredc_inner_recurrence_folds_positionally() {
    let steps = montredc_steps();
    let plan = tekmerion::tools::arith_derive::decode_montredc(&steps)
        .expect("the ARM montredc shape decodes");

    let inner: Vec<Step> = steps
        .iter()
        .filter(|s| s.address >= plan.inner_head && s.address <= plan.inner_test)
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => {
            panic!("the decoded inner body must compose first: {missing}")
        }
    };
    println!(
        "inner body composed ({} instructions); relation = {}",
        inner.len(),
        render(&composed.relation)
    );

    // (a) The whole-slice bound decoder refuses: the counter is reused by the
    //     preamble/corrective loops, so the update is ambiguous.
    let bound = LoopBound::from_decoded(&steps, "arm", &plan.inner_counter, &plan.length);
    match &bound {
        Ok(_) => panic!("the reused counter must not silently decode a single whole-slice bound"),
        Err(other) => println!("whole-slice LoopBound::from_decoded refused: {other:?}"),
    }
    assert!(
        bound.is_err(),
        "the whole-slice bound decoder refuses the ambiguity"
    );

    // (b) Region-scoped certification: select the decoded inner loop by its
    //     header address, then decode the difference exit test.  This is the new
    //     capability, and it succeeds.
    let region_bound = LoopBound::from_decoded_in_region(
        &steps,
        "arm",
        &plan.inner_counter,
        plan.inner_head,
        &plan.length,
    )
    .expect("the decoded inner region certifies a loop bound");
    println!(
        "region-scoped bound: counter={} direction={:?} extent={} blocks={} update=0x{:x}",
        region_bound.counter,
        region_bound.direction,
        region_bound.extent,
        region_bound.region_blocks,
        region_bound.update_offset
    );
    assert_eq!(region_bound.counter, "X8");
    assert_eq!(region_bound.direction, BoundDirection::Up);

    // (c) The unit-front telescoper refuses (it is the wrong rule: a reloaded
    //     register is not a carried value), but the positional fold rule
    //     recognises the decoded store/reload roles and the ratio-B carry pair
    //     and emits the fold.
    match sum_over_bound(&composed.relation, &region_bound) {
        Ok(_) => panic!("the weighted digit/carry relation must not be summed as a unit front"),
        Err(refusal) => {
            println!("sum_over_bound refused: {refusal:?}");
            assert_eq!(
                refusal,
                SummationRefusal::NoTelescopingFront,
                "the unit-front rule is structurally wrong for this loop"
            );
        }
    }
    let fold = sum_weighted_fold_composition(&composed, &region_bound)
        .expect("the decoded store/reload roles and ratio-B carry form a fold");
    println!("discovered fold: {}", fold.render());
    println!(
        "fold scale={} carry_pairs={:?}",
        fold.scale,
        fold.carry_pairs
            .iter()
            .map(|pair| pair.base.clone())
            .collect::<Vec<_>>()
    );
    assert!(
        !fold.carry_pairs.is_empty(),
        "the fold has a ratio-B carry pair: {}",
        fold.render()
    );
    assert!(
        fold.render().contains("store_") && fold.render().contains("reload_"),
        "the store and reload are summed positionally: {}",
        fold.render()
    );
    assert!(
        fold.relation
            .coefficient(&Quantity::value("x11@N"))
            .is_none(),
        "no reloaded register is telescoped: {}",
        fold.render()
    );

    // The fold is not itself the outer residual: `introduce_weighted_sum` wants
    // a `c*W*q` monomial and the outer pass has not been composed, so the
    // candidate invariant cannot emerge from the inner fold alone.
    let outer_weight = ExponentialGhost::for_index_expression(&plan.outer_counter, 1)
        .expect("the outer counter is a symbolic index");
    assert!(
        introduce_weighted_sum(
            &fold.relation,
            &outer_weight,
            &Quantity::value(&plan.multiplier),
            &plan.length,
            |_| FactorClass::Unknown,
        )
        .is_none(),
        "the inner fold does not contain an outer c*W*q residual: {}",
        fold.render()
    );
}

// The discovered inner fold uses only the ratio-B carry rule.  Its carried
// bases are `c` and `x10` with `after = -B*before`; the digit/source pair is
// positional.  No unit-ratio carried value is present, so the corrected
// unit-ratio weighted telescope (T11.59.5.4) leaves this accepted output
// unchanged.
#[test]
fn the_decoded_montredc_fold_uses_only_the_ratio_b_carry_rule() {
    let steps = montredc_steps();
    let plan = tekmerion::tools::arith_derive::decode_montredc(&steps)
        .expect("the ARM montredc shape decodes");
    let inner: Vec<Step> = steps
        .iter()
        .filter(|s| s.address >= plan.inner_head && s.address <= plan.inner_test)
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => panic!("the inner body must compose: {missing}"),
    };
    let bound = LoopBound::from_decoded_in_region(
        &steps,
        "arm",
        &plan.inner_counter,
        plan.inner_head,
        &plan.length,
    )
    .expect("the inner region certifies a bound");
    let fold = sum_weighted_fold_composition(&composed, &bound).expect("the inner fold forms");

    let ratio_b = BasePoly::base_pow(1);
    assert!(!fold.carry_pairs.is_empty(), "the fold has carry pairs");
    for pair in &fold.carry_pairs {
        assert_eq!(
            pair.rho, ratio_b,
            "the discovered carry `{}` is ratio-B, not unit",
            pair.base
        );
        assert_eq!(
            pair.after_coefficient,
            pair.before_coefficient.neg().mul(&ratio_b),
            "after = -B*before for `{}`",
            pair.base
        );
    }
    assert!(
        !fold
            .carry_pairs
            .iter()
            .any(|pair| pair.rho == BasePoly::constant(1)),
        "no unit-ratio carried value is present: {:?}",
        fold.carry_pairs
    );
    assert!(
        fold.relation
            .coefficient(&Quantity::value("x11@N"))
            .is_none(),
        "the reloaded digit is not telescoped: {}",
        fold.render()
    );
    println!(
        "discovered carries: {:?} (all ratio-B)",
        fold.carry_pairs
            .iter()
            .map(|pair| (pair.base.clone(), pair.rho.render(Base::Symbol)))
            .collect::<Vec<_>>()
    );
}

// The fold is the **inner loop**.  The outer per-pass relation (the source add
// `a[k+j]` and the outer carry update) lies outside the inner region, so no outer
// residual exists yet for `introduce_weighted_sum` to consume.  This is the
// precise remaining gap to the candidate invariant.
#[test]
fn the_outer_pass_is_not_part_of_the_inner_fold() {
    let steps = montredc_steps();
    let plan = tekmerion::tools::arith_derive::decode_montredc(&steps)
        .expect("the ARM montredc shape decodes");
    let after_inner: Vec<(i64, String)> = steps
        .iter()
        .filter(|s| s.address > plan.inner_test && s.address <= plan.outer_test)
        .map(|s| (s.address, s.mnemonic.clone()))
        .collect();
    println!("outer steps after the inner loop: {after_inner:?}");
    assert!(
        after_inner.iter().any(|(_, m)| m == "adcs" || m == "adc"),
        "the outer carry update is outside the inner fold"
    );
    assert!(
        after_inner.iter().any(|(address, _)| *address == 0xec),
        "the source add `a[k+j]` is outside the inner fold"
    );
}

// The decoded outer body (the `adcs`/`adc` top-carry update and the
// `adds … a[k+j]` source add) is now composed after the inner fold, using the
// liveness-aware carry-chain lifter.  Substituting the inner fold into the outer
// relation and subtracting the positional store/reload pair forms the outer
// per-pass residual `D_T F`.  The test reports whether the residual contains the
// `c*W*q` monomial `introduce_weighted_sum` reads; a negative is a recorded
// observation, not a fabricated candidate.
#[test]
fn the_fold_consuming_outer_composition_forms_and_a_candidate_is_sought() {
    let steps = montredc_steps();
    let plan = tekmerion::tools::arith_derive::decode_montredc(&steps)
        .expect("the ARM montredc shape decodes");
    let inner: Vec<Step> = steps
        .iter()
        .filter(|s| s.address >= plan.inner_head && s.address <= plan.inner_test)
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => panic!("the inner body must compose: {missing}"),
    };
    let bound = LoopBound::from_decoded_in_region(
        &steps,
        "arm",
        &plan.inner_counter,
        plan.inner_head,
        &plan.length,
    )
    .expect("the inner region certifies a bound");
    let fold = sum_weighted_fold_composition(&composed, &bound).expect("the inner fold forms");

    // The inner latch (the backward branch to `inner_head`) belongs to the inner
    // loop; the outer body starts after it and ends at the outer test.
    let branch_target = |step: &Step| -> Option<i64> {
        let mnemonic = step.mnemonic.as_str();
        if !(mnemonic.starts_with('b') || mnemonic == "cbz" || mnemonic == "cbnz") {
            return None;
        }
        step.operands.iter().find_map(|operand| {
            let head = operand.split_whitespace().next()?;
            i64::from_str_radix(head.strip_prefix("0x")?, 16).ok()
        })
    };
    let inner_latch = steps
        .iter()
        .find(|s| {
            s.address > plan.inner_test
                && s.address <= plan.outer_test
                && branch_target(s) == Some(plan.inner_head)
        })
        .map(|s| s.address)
        .expect("the inner latch is decoded");
    let outer_steps: Vec<Step> = steps
        .iter()
        .filter(|s| s.address > inner_latch && s.address <= plan.outer_test)
        .cloned()
        .collect();
    println!(
        "outer body steps ({}): {:?}",
        outer_steps.len(),
        outer_steps
            .iter()
            .map(|s| (s.address, s.mnemonic.clone()))
            .collect::<Vec<_>>()
    );

    let outer = compose_outer_fold(&fold, &outer_steps, Arch::Arm)
        .expect("the outer carry/source body now composes and substitutes");
    println!("outer composed relation: {}", render(&outer.outer.relation));
    println!(
        "substitution: {:?}",
        outer
            .substitution
            .iter()
            .map(|(entry, exit)| (entry.render(), exit.render()))
            .collect::<Vec<_>>()
    );
    println!(
        "combined relation (fold + outer): {}",
        render(&outer.relation)
    );
    assert!(
        outer
            .substitution
            .iter()
            .any(|(entry, exit)| entry == &Quantity::value("x10@0")
                && exit.render().starts_with("x10@")),
        "the inner accumulator carries into the outer pass: {:?}",
        outer.substitution
    );

    let residual = outer
        .residual()
        .expect("the outer per-pass residual D_T F forms");
    println!("outer per-pass residual D_T F: {}", render(&residual));
    assert!(
        !residual.is_zero(),
        "the residual is the outer carry/source term"
    );

    let outer_weight = ExponentialGhost::for_index_expression(&plan.outer_counter, 1)
        .expect("the outer counter is a symbolic index");
    let atom = Quantity::value(&plan.multiplier);
    // The current boundary, pinned as a structural fact rather than a guess: the
    // per-pass multiplier appears only inside the inner positional product sum
    // (`Σ_k B^k (d·m_k)`), never as a free factor, and the outer exponential
    // weight is not introduced by a single-pass residual.  Both are needed for
    // the `c*W*q` monomial `introduce_weighted_sum` reads.
    assert!(
        residual.coefficient(&atom).is_none(),
        "the multiplier is not yet a free factor of the residual: {}",
        render(&residual)
    );
    assert!(
        residual.coefficient(&outer_weight.quantity()).is_none(),
        "the outer exponential weight is not yet in the residual: {}",
        render(&residual)
    );
    match introduce_weighted_sum(&residual, &outer_weight, &atom, &plan.length, |_| {
        FactorClass::Unknown
    }) {
        Some(introduction) => {
            println!(
                "DISCOVERED c*W*q: coefficient={} correction={}",
                introduction.coefficient.render(),
                introduction.generator.render()
            );
            if let Some(coefficient) = introduction.coefficient.as_quantity() {
                let invariant = weighted_sum_invariant(
                    &Quantity::value("Z"),
                    &outer_weight,
                    &Quantity::value("C"),
                    &Quantity::value("X"),
                    Some(coefficient),
                    &introduction.ghost,
                );
                println!("DISCOVERED candidate invariant: {}", render(&invariant));
            }
        }
        None => {
            println!(
                "NO c*W*q monomial in the residual (recorded negative, not fabricated): {}",
                render(&residual)
            );
        }
    }
}

// The named final bridge: factor the inner positional product
// `Σ_k B^k (d·m_k)` to `d·N` (with `N = Σ_k B^k m_k` the modulus), then sum the
// per-pass contribution over the decoded outer loop to form `N·Q` with the
// existing weighted-sum ghost.  `introduce_weighted_sum` reads the modulus `N`
// as the coefficient and proposes `N·Q`.  No register/task name is a key: the
// counter and roles come from `decode_montredc`, the modulus from the decoded
// load role, and the multiplier from the factored relation.
#[test]
fn the_factoring_and_ratio_b_outer_sum_yield_the_candidate() {
    let steps = montredc_steps();
    let plan = tekmerion::tools::arith_derive::decode_montredc(&steps)
        .expect("the ARM montredc shape decodes");
    let inner: Vec<Step> = steps
        .iter()
        .filter(|s| s.address >= plan.inner_head && s.address <= plan.inner_test)
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => panic!("the inner body must compose: {missing}"),
    };
    let bound = LoopBound::from_decoded_in_region(
        &steps,
        "arm",
        &plan.inner_counter,
        plan.inner_head,
        &plan.length,
    )
    .expect("the inner region certifies a bound");
    let fold = sum_weighted_fold_composition(&composed, &bound).expect("the inner fold forms");

    // The decoded region definitions/uses: the general coefficient rule
    // classifies each factor by whether the inner region writes it, not by a
    // modulus-load pattern.  The bases are the memory-role values and the
    // decoded multiplier; the counts come from the instruction effect model.
    let base_of = |name: &str| name.split('@').next().unwrap_or(name).to_string();
    let mut bases: Vec<String> = Vec::new();
    for role in &composed.memory {
        match role {
            MemoryRole::Load { destination, .. } => bases.push(base_of(destination)),
            MemoryRole::Store { value, .. } => bases.push(base_of(value)),
        }
    }
    bases.push(plan.multiplier.to_ascii_lowercase());
    let region =
        RegionDefinitions::from_steps(&steps, Arch::Arm, plan.inner_head, plan.inner_test, bases);

    // T11.60.6.5: the factoring consumes the cofactor's preservation certificate
    // (a dominating definition, no reachable clobber), not the indexed-load
    // provenance.  `from_steps` derives it from the CFG-aware reaching
    // definitions, so a clobber on a reachable arm would refuse here.
    let cofactor_certificate = region
        .certificate("x9")
        .expect("the multiplier has a decoded preservation certificate");
    assert_eq!(cofactor_certificate.invariance, LoopInvariance::Invariant);
    assert!(cofactor_certificate.dominated);
    assert!(!cofactor_certificate.clobber_reachable);

    // Step 1: factor the inner positional product under the one general rule:
    // the invariant factor (the multiplier) becomes the coefficient `d`, and the
    // variant limb's positional sum becomes the coefficient parameter `N`.
    let factored = factor_positional_products(&fold.relation, &composed.memory, &bound, &region)
        .expect("the inner product sum factors to a cofactor times the modulus");
    println!("factored inner fold: {}", factored.render());
    assert_eq!(factored.moduli.len(), 1, "exactly one modulus product");
    let modulus = &factored.moduli[0];
    println!(
        "modulus N = {} ; cofactor d = {}",
        modulus.modulus.render(),
        modulus.cofactor.render()
    );
    assert!(
        modulus.modulus.render().contains("x13") && modulus.modulus.render().contains("nsum"),
        "N is the positional sum over the modulus limb load: {}",
        modulus.modulus.render()
    );
    assert!(
        modulus.cofactor.render().starts_with("x9"),
        "d is the per-pass multiplier read from the relation: {}",
        modulus.cofactor.render()
    );
    // T11.59.5.1: the factoring is justified by the admitted library fact, and
    // T11.59.5.2: `N` lands in the coefficient, not in the monomial.
    assert_eq!(modulus.justification, NSUM_LMUL_WEIGHTED);
    assert_eq!(modulus.modulus_coefficient, BasePoly::modulus());
    // The one general rule: the multiplier `d` is decoded as invariant (no write
    // inside the inner region) and the modulus `N` is the positional sum of the
    // variant limb.  They are two distinct parameters with distinct identities.
    assert_eq!(modulus.cofactor_parameter.kind, ParameterKind::Invariant);
    assert_eq!(
        modulus.cofactor_parameter.preservation.writes_inside, 0,
        "the multiplier is not written inside the inner region"
    );
    assert!(
        modulus.cofactor_parameter.preservation.definitions_before >= 1,
        "the multiplier has a reaching definition outside the inner region"
    );
    assert_eq!(modulus.modulus_parameter.kind, ParameterKind::PositionalSum);
    assert!(
        modulus.modulus_parameter.preservation.writes_inside >= 1,
        "the modulus limb is written inside the inner region"
    );
    assert_ne!(
        modulus.cofactor_parameter.identity, modulus.modulus_parameter.identity,
        "the multiplier and the modulus are independent parameters"
    );
    let factored_term = Monomial::of(modulus.cofactor.clone());
    assert_eq!(
        factored.relation.coefficient_of(&factored_term),
        Some(&BasePoly::modulus().neg()),
        "the product is `d` with coefficient `N` (sign from the fold's right-hand side): {}",
        factored.render()
    );
    assert!(
        factored
            .relation
            .terms()
            .iter()
            .all(|(monomial, _)| monomial.degree() <= 2),
        "N is a coefficient, so no monomial exceeds degree 2"
    );
    // The decoded roles support naming the summand as the modulus: its load base
    // is the decoded modulus array, distinct from the destination array.
    match &modulus.load {
        Some(MemoryRole::Load { base, .. }) => {
            assert!(
                base.eq_ignore_ascii_case(&plan.modulus_base),
                "N sums the decoded modulus array ({} vs {})",
                base,
                plan.modulus_base
            );
            assert!(
                !base.eq_ignore_ascii_case(&plan.dest_base),
                "the modulus array is not the destination array"
            );
        }
        other => panic!("the modulus factor must be an indexed load, got {other:?}"),
    }

    // Step 2: outer composition with substitution (the boundary relation).
    let branch_target = |step: &Step| -> Option<i64> {
        let mnemonic = step.mnemonic.as_str();
        if !(mnemonic.starts_with('b') || mnemonic == "cbz" || mnemonic == "cbnz") {
            return None;
        }
        step.operands.iter().find_map(|operand| {
            let head = operand.split_whitespace().next()?;
            i64::from_str_radix(head.strip_prefix("0x")?, 16).ok()
        })
    };
    let inner_latch = steps
        .iter()
        .find(|s| {
            s.address > plan.inner_test
                && s.address <= plan.outer_test
                && branch_target(s) == Some(plan.inner_head)
        })
        .map(|s| s.address)
        .expect("the inner latch is decoded");
    let outer_steps: Vec<Step> = steps
        .iter()
        .filter(|s| s.address > inner_latch && s.address <= plan.outer_test)
        .cloned()
        .collect();
    let outer = compose_outer_fold(&fold, &outer_steps, Arch::Arm)
        .expect("the outer carry/source body composes and substitutes");
    println!("outer composed relation: {}", render(&outer.outer.relation));

    // Step 3: sum the per-pass contribution over the decoded outer loop.
    let outer_bound = LoopBound::from_decoded_in_region(
        &steps,
        "arm",
        &plan.outer_counter,
        plan.outer_head,
        &plan.outer_bound,
    )
    .expect("the outer region certifies a bound");
    println!(
        "outer region bound: counter={} direction={:?} extent={}",
        outer_bound.counter, outer_bound.direction, outer_bound.extent
    );
    let weighted = sum_outer_weighted(&factored, &outer_bound, &plan.outer_counter)
        .expect("the outer ratio-B weighted sum forms");
    println!(
        "outer weight W index = {} ; Q = {}",
        weighted.weight.index(),
        weighted.ghost.sum_term().render()
    );
    println!("outer weighted residual N*W*d: {}", weighted.render());

    // Step 4: the introduction reads N from the coefficient and proposes N*Q.
    let introduction = introduce_weighted_sum(
        &weighted.residual,
        &weighted.weight,
        &weighted.atom,
        &outer_bound.extent,
        |_| FactorClass::Unknown,
    )
    .expect("the outer residual has the W*d shape with coefficient N");
    println!(
        "DISCOVERED coefficient N = {}",
        introduction.scalar.render(Base::Symbol)
    );
    println!(
        "DISCOVERED correction N*Q = {}*{}",
        introduction.scalar.render(Base::Symbol),
        introduction.generator.render()
    );
    assert!(
        introduction.coefficient.is_identity(),
        "the non-ghost, non-weight part is the identity monomial: {}",
        introduction.coefficient.render()
    );
    assert_eq!(
        introduction.scalar,
        BasePoly::modulus().neg(),
        "the modulus N is read from the coefficient, not supplied (sign from the fold's RHS)"
    );
    assert_eq!(
        introduction.generator,
        Monomial::of(introduction.ghost.quantity()),
        "the proposed correction is N*Q, linear in Q"
    );

    // The label is produced at the fold's construction site (T11.59.5.3), not
    // attached later by this test.  Under T11.60.7.1 a construction-site label is
    // a `DerivedCandidate`: it is not a certified discovery, whatever its name.
    assert_eq!(fold.label.level(), CertificationLevel::DerivedCandidate);
    assert!(!fold.label.counts_as_certified_discovery());
    assert!(!fold.label.counts_as_algebraic_certification());
    assert!(!fold.label.counts_as_machine_semantic_certification());
    assert!(!fold.label.counts_as_accepted_proof());
    assert!(fold.label.relation_digest().is_some());
    // T11.62.6.1: a construction-site label names only the relation.  It does
    // not claim a context or a certificate, so promotion will adopt the digests
    // of the witness that actually verifies it.
    assert!(fold.label.context_digest().is_none());
    assert!(fold.label.certificate_digest().is_none());
    assert!(fold.label.checker_identity().is_none());
    assert!(!fold.label.is_fully_bound());
    let labelled = fold.discovered();
    assert_eq!(labelled.level(), CertificationLevel::DerivedCandidate);
    assert_eq!(labelled.site, "sum_weighted_fold");
    assert_eq!(labelled.relation, fold.relation);
    assert!(!labelled.counts_as_accepted_proof());

    // The parameterised shape, now with `N` as a coefficient in Z[B][N].  The
    // sign of the coefficient is the decoded residual's sign (the contribution
    // sits on the fold's right-hand side); the overall boundary orientation is
    // not pinned until the loop-carried frame is assembled.  Z/C/X are
    // placeholders for that boundary.  The discovered structural content is `N`
    // (coefficient) and `Q` (linear).
    let invariant = weighted_sum_invariant_with_coefficient(
        &Quantity::value("Z"),
        &weighted.weight,
        &Quantity::value("C"),
        &Quantity::value("X"),
        &introduction.scalar,
        &introduction.ghost,
    );
    println!(
        "PARAMETERISED shape (Z/C/X placeholders): {}",
        render(&invariant)
    );
    assert!(
        invariant
            .coefficient_of(&Monomial::of(introduction.ghost.quantity()))
            .is_some(),
        "N*Q is the degree-1 monomial Q with coefficient N"
    );

    // ------------------------------------------------------------------
    // T11.59.5.6: the outer composition obligations, as far as they decode.
    // ------------------------------------------------------------------

    // (a) Multiplier invariance `forall k<K, d_k = d`: `x9` has a reaching
    //     definition before the inner head and no write inside the inner loop.
    let invariance = multiplier_invariance(
        &steps,
        Arch::Arm,
        plan.inner_head,
        plan.inner_test,
        &plan.multiplier,
    )
    .expect("the per-pass multiplier is invariant across the inner loop");
    println!(
        "multiplier invariance: {} defined {} time(s) before the inner head, {} writes inside",
        invariance.register, invariance.definitions_before, invariance.writes_inside
    );
    assert_eq!(invariance.writes_inside, 0);

    // (b) Positional correspondence: the store is at `k-1`, the reload at `k`,
    //     and the outer source index is the block base plus the outer counter.
    let correspondence =
        positional_correspondence(&steps, Arch::Arm, &bound, &composed.memory, &outer_steps)
            .expect("the store shift and outer source step decode");
    println!(
        "positional correspondence: store shift {}, reload shift {}, source {} + {}, block {}",
        correspondence.store_shift,
        correspondence.reload_shift,
        correspondence.source.base,
        correspondence.source.outer,
        correspondence.block
    );
    assert_eq!(correspondence.store_shift, -1);
    assert_eq!(correspondence.reload_shift, 0);

    // (c) Branch path condition around the conditional source load/add.
    let condition = conditional_source_block(&steps, Arch::Arm, &plan.source_base, inner_latch)
        .expect("a forward branch guards the source load");
    println!(
        "branch path condition: {} at 0x{:x} skips the source load at 0x{:x}",
        condition.condition,
        condition.address,
        condition.source_load.unwrap_or(0)
    );
    assert_eq!(condition.condition, "b.hs");
    // T11.60.6.3: both paths compose into the joined relation.  The not-taken
    // path executes the guarded `ldr x13, [x3, …]`; the taken path skips it (no
    // source contribution).  The relation names both: the guarded contribution
    // and the taken guard.
    assert_eq!(
        condition.not_taken_contribution,
        Some(Quantity::value("x13"))
    );
    assert_eq!(condition.taken_contribution, None);
    assert!(condition.relation.mentions(&Quantity::value("x13")));
    assert!(condition.relation.mentions(&Quantity::value(format!(
        "guard_taken@{:#x}",
        condition.address
    ))));

    // (d) The shift frame and the aligned elimination.
    //
    // The fold states each inner carry exit at `B^K * atom` (an opaque
    // `WeightedBoundary`); the outer body reads the same atom plainly.  These
    // name the same program point, so the weight is the inner extent `K`.  The
    // scoped power `R = B^K` (with its definition and preservation certificate)
    // factors the boundary as `R * atom`; the exact elimination then substitutes
    // the outer read for `atom` instead of equating `B^K*atom` with `atom`.  That
    // is the generic fix for `PositionalWeightMismatch`.
    let power = scoped_power_for(&fold, &steps, Arch::Arm, plan.outer_head, plan.outer_test)
        .expect("the inner extent is preserved across the outer region");
    println!(
        "scoped power: {} ; preservation: register {} not written in [{:#x},{:#x}] (writes {})",
        power.definition(),
        power.preservation.register,
        power.preservation.region_head,
        power.preservation.region_test,
        power.preservation.writes_inside
    );
    assert_eq!(power.preservation.writes_inside, 0);
    let aligned = align_weighted_boundaries(&fold, &power)
        .expect("the fold's `B^K` boundaries factor as `R * atom`");
    assert_eq!(aligned.aligned.len(), 2, "both carry exits are aligned");
    println!(
        "aligned fold: {}",
        aligned.relation.render_with(Base::Symbol, &aligned.order)
    );

    // (d1) T11.61.4.2: the guarded source prefix.  The outer body's source limb is
    //      the `b.hs`-guarded `ldr x13, [x3, (k+p)<<3]`; the branch path condition
    //      names both paths (`src_p = (1 - g_p) * limb`).  The full source term is
    //      the positional sum `X_source = R * Σ_p B^p src_p`, with `R = B^k` the
    //      block weight -- the `X` the closed invariant carries.
    let source_prefix =
        guarded_source_prefix(&condition, &outer_bound, &plan.outer_counter, &power)
            .expect("the guarded source forms a positional sum over the outer index");
    println!(
        "guarded source prefix: X_source = {} * {}",
        source_prefix.positional.factors()[0].render(),
        source_prefix.positional.factors()[1].render()
    );
    println!(
        "guarded source sum: {} ; guard relation: {}",
        source_prefix.source_sum.render(),
        render(&source_prefix.relation)
    );
    assert_eq!(source_prefix.ghost.prefix_length(), outer_bound.extent);
    assert!(
        source_prefix.relation.mentions(&Quantity::value("x13")),
        "the guarded limb is named, not assumed"
    );
    assert!(
        source_prefix.relation.mentions(&Quantity::value(format!(
            "guard_taken@{:#x}",
            condition.address
        ))),
        "the guard is kept"
    );
    // T11.62.4.5: the guarded source zero path.  The branch relation is
    // `source_contribution + guard_taken*x13 = x13`, i.e. the source is
    // `(1 - guard_taken)*x13`: zero when the guard is taken.
    assert!(
        guarded_source_is_zero_when_taken(
            &condition.relation,
            &Quantity::value(format!("source_contribution@{:#x}", condition.address)),
            &Quantity::value(format!("guard_taken@{:#x}", condition.address)),
            &Quantity::value("x13"),
        ),
        "the guarded source is (1-g)*x13, zero on the taken path: {}",
        render(&condition.relation)
    );

    let mut aligned_fold = fold.clone();
    aligned_fold.relation = aligned.relation.clone();
    aligned_fold.order = aligned.order.clone();
    let eliminated = eliminate_inner_exit(&aligned_fold, &outer.substituted)
        .expect("the aligned exit is eliminated exactly (no PositionalWeightMismatch)");
    assert!(
        eliminated
            .relation
            .coefficient(&Quantity::value("c@X0"))
            .is_none(),
        "the inner carry exit is gone: {}",
        render(&eliminated.relation)
    );
    assert!(
        eliminated.relation.mentions(&Quantity::value("x10@2")),
        "the outer read takes its place"
    );
    println!("eliminated relation: {}", render(&eliminated.relation));

    // The frame is a **shift**, not an update: the store is at `j-1` so it says
    // `B*Z'`, and the reload at `j` says `Z`.  Deriving that from the decoded
    // shifts (never from a name) gives the per-pass equation.
    let frame = shift_frame(
        &eliminated.relation,
        &eliminated.order,
        &fold.store,
        &fold.reload,
        &bound,
        &correspondence,
    )
    .expect("the decoded `j-1` store and `j` reload form a shift frame");
    println!(
        "shift frame: store shift {} => {}*{} ; reload shift {} => {}*{}",
        frame.store_shift,
        frame.next_coefficient.render(Base::Symbol),
        frame.next.render(),
        frame.reload_shift,
        frame.current_coefficient.render(Base::Symbol),
        frame.current.render()
    );
    println!("shift-frame relation: {}", frame.render());
    assert_eq!(frame.store_shift, -1);
    assert_eq!(frame.next_coefficient, BasePoly::base_pow(1));
    assert_eq!(frame.current_coefficient, BasePoly::constant(1));
    assert!(
        frame.relation.coefficient(&frame.next).is_some()
            && frame.relation.coefficient(&frame.current).is_some(),
        "the shift frame relates Z' and Z: {}",
        frame.render()
    );

    // (d2) T11.61.4.1: assemble the potential **directly** as `I = W*Z - N*Q`.
    //      The `W*Z` generator sits next to the discovered `N*Q`; the sign is not
    //      left open.  The residual the transition carries is the drift of
    //      `W*Z`, `+N*W*d` (the contribution sits on the left of the per-pass
    //      recurrence); the fold states it on the right, so `weighted.residual`
    //      is negated to its drift orientation.  `ResidualCancellation` then
    //      pins the orientation mechanically and the sign it chose is recorded.
    let drift = weighted.residual.scale(&BasePoly::constant(-1));
    let potential = assemble_potential(
        &drift,
        &weighted.weight,
        &frame.current,
        &weighted.atom,
        &outer_bound.extent,
        |_| FactorClass::LoopInvariant,
    )
    .expect("the +N*W*d drift pins the potential orientation");
    println!(
        "potential orientation = {:?} ; coefficient N = {} ; certificate = {}",
        potential.orientation,
        potential.coefficient.render(Base::Symbol),
        potential.certificate().check()
    );
    println!(
        "assembled potential (I = W*Z - N*Q): {}",
        render(&potential.potential)
    );
    assert_eq!(
        potential.orientation,
        PotentialOrientation::ValueMinusCorrection,
        "the +N*W*d drift subtracts the correction"
    );
    assert_eq!(potential.coefficient, BasePoly::modulus());
    assert!(potential.certificate().check());
    assert!(potential.remaining().is_zero());
    assert_eq!(
        potential.potential.coefficient_of(&Monomial::product(
            &weighted.weight.quantity(),
            &frame.current
        )),
        Some(&BasePoly::constant(1)),
        "the `W*Z` generator has a unit coefficient"
    );
    assert_eq!(
        potential.potential.coefficient(&potential.ghost.quantity()),
        Some(&BasePoly::modulus().neg()),
        "the assembled potential subtracts `N*Q`: {}",
        render(&potential.potential)
    );
    // The sign is checked, not assumed: the same residual in its opposite
    // orientation has the opposite mechanical sign, so a caller claiming
    // `W*Z - N*Q` for it is refused.
    let refusal = assemble_potential_with_orientation(
        &weighted.residual,
        &weighted.weight,
        &frame.current,
        &weighted.atom,
        &outer_bound.extent,
        |_| FactorClass::LoopInvariant,
        PotentialOrientation::ValueMinusCorrection,
    );
    assert_eq!(
        refusal,
        Err(PotentialRefusal::OrientationMismatch {
            claimed: PotentialOrientation::ValueMinusCorrection,
            mechanical: PotentialOrientation::ValuePlusCorrection,
        }),
        "the opposite residual cannot support the claimed sign"
    );

    // (e) The destination-array loop-carried frame `Z_{p+1} = Z'_p`.  Pass `p`
    //     stores the positional value `Z'_p`; pass `p+1` reloads it as
    //     `Z_{p+1}`.  The frame is derived from the decoded store/reload roles
    //     and their decoded shifts (same destination array, store index strictly
    //     below the reload index), never from a name.  Substituting it into the
    //     per-pass shift frame gives `B*Z_{p+1} = Z_p + d*N + top-carry`, the
    //     recurrence the outer telescope sums.
    let carried = loop_carried_frame(&frame, &fold.store, &fold.reload)
        .expect("the decoded `j-1` store and `j` reload carry across passes");
    println!(
        "loop-carried frame (shift {} < reload {}): {}",
        carried.store_shift,
        carried.reload_shift,
        render(&carried.relation)
    );
    assert_eq!(
        carried.relation.coefficient(&carried.successor),
        Some(&BasePoly::constant(1))
    );
    assert_eq!(
        carried.relation.coefficient(&carried.stored),
        Some(&BasePoly::constant(-1))
    );
    let telescope = telescope_loop_carried(&frame, &carried);
    println!("per-pass recurrence: {}", telescope.render());
    assert_eq!(
        telescope.contribution.len(),
        1,
        "the positional product is the sole contribution"
    );
    assert!(
        telescope.contribution[0].0.render().contains("x9")
            && telescope.contribution[0].0.render().contains("x13"),
        "the contribution is the positional product `sum (x9*x13)`: {}",
        telescope.contribution[0].0.render()
    );
    assert!(
        !telescope.top_carry_empty,
        "the top carries are not empty on this routine: {}",
        render(&telescope.top_carry)
    );

    // (e2) T11.61.4.2: the per-pass **register frame** through the top-word store.
    //      The shift frame's `Z'` is only the inner store's low limbs; the top
    //      limb at position `k-1` is written by the second, shifted store
    //      `str x10, [x1, (k-1)<<3]` at 0xf8.  Completing the successor with that
    //      store states `B*Z_{p+1} = B*Z'_p + R*x10@2`, whose substitution into
    //      the shift frame cancels the outer exit `R*x10@2` exactly.  The stored
    //      register is resolved to its decoded SSA exit version (`x10@2`), never
    //      assumed.
    let mut top = top_word_store(&steps, Arch::Arm, &plan.dest_base, &plan.length)
        .expect("the top-word store decodes from `sub` + `str`");
    let stored_exit = exit_version(&outer.substituted, &top.value.render())
        .expect("the stored high word is an exit version of the composed body");
    top.value = stored_exit;
    println!(
        "top-word store: str {} at 0x{:x} to {} [(k-1) limb]",
        top.value.render(),
        top.address,
        top.base
    );
    let completed = complete_successor(&carried, &top, &power)
        .expect("the top store writes the loop-carried destination array");
    println!("completed successor: {}", completed.render());
    let completed_telescope = telescope_completed(&frame, &carried, &completed);
    println!(
        "completed per-pass recurrence: {}",
        completed_telescope.render()
    );
    assert!(
        completed_telescope
            .relation
            .coefficient_of(&Monomial::product(&power.quantity(), &top.value))
            .is_none(),
        "the outer exit `R*{:?}` is cancelled exactly: {}",
        top.value.render(),
        completed_telescope.render()
    );
    assert_eq!(
        completed_telescope.relation.coefficient(&carried.successor),
        Some(&BasePoly::base_pow(1)),
        "the successor is the full array"
    );

    // The register frame `B*Z_{p+1} - B*Z'_p - R*top = 0` is the equation, and it
    // is what completes the destination-array carry.
    assert_eq!(
        completed.relation.coefficient(&carried.successor),
        Some(&BasePoly::base_pow(1))
    );
    assert_eq!(
        completed.relation.coefficient(&carried.stored),
        Some(&BasePoly::base_pow(1).neg())
    );
    assert_eq!(
        completed
            .relation
            .coefficient_of(&Monomial::product(&power.quantity(), &top.value)),
        Some(&BasePoly::constant(-1))
    );

    // (e3) T11.62.4.2/.3: the combined accumulator `T = Z + R*C`.
    //
    // Instead of treating the outer carry `x14` as a residual, fold the
    // destination value and its high carry into one accumulator. Substituting
    // `Z = T - R*x14` into the completed recurrence cancels the whole `x14`
    // frame, and the canonical ratio-B front reads the per-pass target directly
    // from the relation (no manual transcription).
    let x14_in = Quantity::value("x14@0");
    let x14_out = Quantity::value("x14@2");
    let power_quantity = power.quantity();
    let accumulator_cur = CombinedAccumulator::new(
        Quantity::value("T_x1"),
        frame.current.clone(),
        x14_in.clone(),
        power_quantity.clone(),
    );
    let accumulator_succ = CombinedAccumulator::new(
        Quantity::value("T_x1_succ"),
        carried.successor.clone(),
        x14_out.clone(),
        power_quantity.clone(),
    );
    let combined_step =
        accumulator_succ.eliminate(&accumulator_cur.eliminate(&completed_telescope.relation));
    let combined = CombinedPass::from_relation(
        combined_step,
        Quantity::value("T_x1"),
        Quantity::value("T_x1_succ"),
    )
    .expect("the combined pass is the ratio-B front B*T' - T = contribution");
    println!("combined accumulator: T_x1 = Z_x1 + R_X0*x14@0 ; T_x1_succ = Z_x1_succ + R_X0*x14@2");
    println!("combined per-pass target: {}", combined.render());
    assert!(combined.check(), "the combined pass replays");
    assert!(
        !combined.relation.mentions(&x14_in) && !combined.relation.mentions(&x14_out),
        "the whole outer x14 frame cancels: {}",
        combined.render()
    );
    assert!(
        combined.contribution.mentions(&Quantity::value("x13@0")),
        "the guarded source survives as a contribution: {}",
        render(&combined.contribution)
    );
    let c0 = Quantity::carry_label("c0");
    let high = Quantity::value("x10@0");
    assert!(
        combined.contribution.mentions(&c0) && combined.contribution.mentions(&high),
        "the entry pair c0 + x10@0 is the only entry term: {}",
        render(&combined.contribution)
    );
    let combined_labelled = combined.discovered();
    assert_eq!(
        combined_labelled.level(),
        CertificationLevel::DerivedCandidate
    );
    assert_eq!(combined_labelled.site, "combined_accumulator_pass");
    assert!(!combined_labelled.counts_as_accepted_proof());

    // The canonical per-pass bracket (derived, not transcribed): with
    // `B*Z_succ = Z + dN + bracket`, the bracket is `-top_carry` of the
    // completed telescope. The previously documented bracket was its negation.
    let bracket = completed_telescope.top_carry.scale(&BasePoly::constant(-1));
    println!("canonical per-pass bracket: {}", render(&bracket));
    let r_x14_out = Monomial::product(&power_quantity, &x14_out);
    let r_x14_in = Monomial::product(&power_quantity, &x14_in);
    assert_eq!(
        bracket.coefficient_of(&r_x14_out),
        Some(&BasePoly::base_pow(1).neg()),
        "the canonical bracket subtracts B*R*x14@2"
    );
    assert_eq!(
        bracket.coefficient_of(&r_x14_in),
        Some(&BasePoly::constant(1)),
        "the canonical bracket adds R*x14@0"
    );
    assert_eq!(
        completed_telescope.top_carry.coefficient_of(&r_x14_out),
        Some(&BasePoly::base_pow(1)),
        "the printed top carry (the negation) adds B*R*x14@2"
    );

    // (e4) T11.63.1: the inverse precondition and the **truncated** entry
    // cancellation.  The decoded `mul x9,x11,x6` keeps only
    // `q = (x11@0 * x6) MOD B`; the high word `u` is a ghost.  Binding the
    // decoded roles removes the old `q = z0*w` premise.
    assert_eq!(plan.inverse, "X6");
    assert_eq!(plan.multiplier, "X9");
    let n0 = Quantity::value("x13@0");
    let w = Quantity::value(plan.inverse.to_ascii_lowercase());
    let z0 = Quantity::value("x11@0");
    let q = Quantity::value(plan.multiplier.to_ascii_lowercase());
    let u = Quantity::value("u_trunc_x9");
    let low = Quantity::value("x12@0");
    let precondition = InversePrecondition::admit(n0.clone(), w.clone());
    let cancellation = EntryCancellation::derive(
        &precondition,
        z0.clone(),
        q.clone(),
        u.clone(),
        low.clone(),
        high.clone(),
        c0.clone(),
    );
    println!(
        "inverse precondition ({}) ; truncated entry cancellation: {}",
        precondition.fact.id,
        render(&cancellation.vanishing)
    );
    println!(
        "entry carry e = z0*C_inv - u*n0 ; entry low word vanishes: {} ; entry carries: {}",
        render(&cancellation.low_word),
        render(&cancellation.carry_definition)
    );
    assert_eq!(precondition.fact, MONT_INVERSE_PRECONDITION);
    assert_eq!(cancellation.fact, MONT_ENTRY_CARRY);
    assert!(cancellation.check());
    assert!(cancellation.low_word_vanishes());
    assert_eq!(cancellation.low_carry, c0);
    assert_eq!(cancellation.high, high);
    assert_eq!(cancellation.entry_carry, Quantity::value("e_entry"));
    assert!(
        cancellation.entry_carry_definition.mentions(&u),
        "the entry carry retains the discarded high word: {}",
        render(&cancellation.entry_carry_definition)
    );
    assert!(
        cancellation
            .entry_carry_under_exact_truncation(None)
            .is_none(),
        "the old e = z0*C_inv premise is refused unless u = 0 is separately discharged"
    );

    // (e4a) The first-limb / inner-fold positional composition:
    //       `(Z + q*n)/B = e + Z_hi + q*n_hi` with `Z = z0 + B*Z_hi` and
    //       `n = n0 + B*n_hi`.  T11.65.11 feeds it from the decoded relation,
    //       not from names chosen here:
    //         * accumulator  Z  = `T_x1`      = `Z_x1 + R_X0*x14@0`  (the combined
    //                                             accumulator, `CombinedAccumulator`);
    //         * successor    Z' = `T_x1_succ` = `Z_x1_succ + R_X0*x14@2` (the
    //                                             shifted accumulator);
    //         * modulus      n  = the decoded positional sum over `x13`;
    //         * first limbs     = `x11@0` (accumulator) and `x13@0` (modulus);
    //         * multiplier   q  = `x9` (the decoded, truncated `mul` word);
    //         * entry carry  e  = `c0 + x10@0` (`cancellation.entry_carry`).
    //       The positional high parts `Z_hi` and `n_hi` are the only quantities
    //       with no decoded register atom (a positional sum has no tail
    //       operation); they are the fold input's general structural fields.
    let accumulator_high = Quantity::value("T_hi");
    let modulus_high = Quantity::value("n_hi");
    let first_limb = cancellation.first_limb_composition(
        combined.current.clone(),
        combined.successor.clone(),
        modulus.modulus.clone(),
        accumulator_high.clone(),
        modulus_high.clone(),
    );
    println!(
        "first-limb composition (fed from the decoded relation): {}",
        render(&first_limb.composition)
    );
    assert!(first_limb.check(&cancellation));
    assert_eq!(first_limb.accumulator, combined.current);
    assert_eq!(first_limb.quotient, combined.successor);
    assert_eq!(first_limb.modulus, modulus.modulus);
    assert_eq!(first_limb.accumulator_high, accumulator_high);
    assert_eq!(first_limb.modulus_high, modulus_high);
    assert_eq!(first_limb.z0, cancellation.z0);
    assert_eq!(first_limb.modulus_limb, cancellation.modulus_limb);
    assert_eq!(first_limb.multiplier, cancellation.multiplier);
    assert_eq!(first_limb.entry_carry, cancellation.entry_carry);
    assert!(
        combined.contribution.mentions(&c0) && combined.contribution.mentions(&high),
        "the inner fold consumes the entry pair: {}",
        render(&combined.contribution)
    );

    // (e5) T11.62.4.2: the weighted transport `n*Q + R*A`.  Its finite
    // telescoping certificate is the general mechanism; the *recovered*
    // combined relation below is the one the pipeline actually produced.
    let transport = weighted_transport_contribution(
        &BasePoly::modulus(),
        &weighted.ghost,
        &source_prefix.ghost,
        &power_quantity,
    );
    println!(
        "weighted transport contribution (n*Q + R*A): {}",
        render(&transport)
    );
    assert_eq!(
        transport.coefficient_of(&Monomial::of(weighted.ghost.quantity())),
        Some(&BasePoly::modulus()),
        "n*Q has coefficient N"
    );
    assert_eq!(
        transport.coefficient_of(&Monomial::product(
            &power_quantity,
            &source_prefix.ghost.quantity()
        )),
        Some(&BasePoly::constant(1)),
        "R*A has unit coefficient"
    );

    // (e5a) Consume the **actual recovered combined relation**, not a
    //       separately constructed `generic_pass`.  The relation is the one
    //       read from `completed_telescope`; adding the corrected carry
    //       definition `c0 + high - e = 0` replaces the entry pair by `e`.
    let recovered = CombinedPass::from_relation(
        combined.relation.add(&cancellation.carry_definition),
        combined.current.clone(),
        combined.successor.clone(),
    )
    .expect("the recovered combined relation is still a ratio-B front");
    println!(
        "recovered combined target with the corrected carry: {}",
        recovered.render()
    );
    assert!(
        recovered.contribution.mentions(&cancellation.entry_carry),
        "the recovered target folds the machine entry carry e: {}",
        render(&recovered.contribution)
    );
    assert!(
        !recovered.contribution.mentions(&c0) && !recovered.contribution.mentions(&high),
        "the raw entry pair is replaced by e: {}",
        render(&recovered.contribution)
    );
    assert!(
        recovered.contribution.mentions(&Quantity::value("x13@0")),
        "the guarded source survives as a contribution: {}",
        render(&recovered.contribution)
    );
    let recovered_labelled = recovered.discovered();
    assert_eq!(recovered_labelled.site, "combined_accumulator_pass");
    assert_eq!(
        recovered_labelled.level(),
        CertificationLevel::DerivedCandidate
    );
    assert!(!recovered_labelled.counts_as_accepted_proof());
    for passes in 1..=3 {
        let verdicts = telescope_check(
            &recovered,
            passes,
            std::slice::from_ref(&power_quantity),
            &precondition,
            &cancellation,
        );
        assert_eq!(
            verdicts.symbolic_transport,
            SymbolicTransportVerdict::Telescopes,
            "the actual recovered combined relation telescopes symbolically for {passes} passes"
        );
        // The full contribution also carries transport terms (`n*d`, `R*a`, the
        // guarded source, ...), which are not entry atoms.  The machine layer
        // refuses that by name instead of silently projecting it away.
        assert!(
            matches!(
                verdicts.small_radix,
                Err(MachineTransitionRefusal::UnassignedQuantity { .. })
            ),
            "the machine layer refuses the full contribution's transport terms: {:?}",
            verdicts.small_radix
        );
        // The convenience supplies no kernel witness, so it never certifies.
        assert!(
            matches!(
                verdicts.machine_certification,
                MachineCertification::Unavailable(_)
            ),
            "the grid and the telescope are not universal certification: {:?}",
            verdicts.machine_certification
        );
    }

    // The recovered relation's entry term is the corrected machine carry `e`, so
    // its entry target is accepted by the small-radix search when checked as its
    // own pass (the machine layer is not given the transport terms).
    assert_eq!(
        recovered
            .contribution
            .coefficient(&cancellation.entry_carry),
        Some(&BasePoly::constant(1)),
        "the recovered target folds the machine entry carry e: {}",
        render(&recovered.contribution)
    );
    let mut entry_contribution = LinearEquation::zero();
    entry_contribution.add_term(cancellation.entry_carry.clone(), BasePoly::constant(1));
    let entry_pass = CombinedPass::build(
        recovered.successor.clone(),
        recovered.current.clone(),
        entry_contribution,
    );
    let entry_verdicts = telescope_check(
        &entry_pass,
        3,
        std::slice::from_ref(&power_quantity),
        &precondition,
        &cancellation,
    );
    assert_eq!(
        entry_verdicts.small_radix,
        Ok(None),
        "the recovered entry target is the machine entry carry at every tested radix"
    );

    // (e4b) T11.65.11: absorb the decoded prologue limb into the shift frame.
    //       The four origins are now the decoded ones: the accumulator split
    //       `T_x1 = x11@0 + B*T_hi`, the scaled modulus split `x9*N = x9*x13@0 +
    //       B*x9*n_hi`, the prologue limb `x11@0 + x9*x13@0 = B*e_entry` (the
    //       cancellation's `vanishing`), and the shifted accumulator
    //       `T_x1_succ = e_entry + T_hi + x9*n_hi`.  The certified relation is
    //       the residual-free front `B*T_x1_succ = T_x1 + x9*N`; the entry
    //       carry `e` is internal.
    let absorbed = first_limb.absorb_prologue();
    println!(
        "decoded prologue absorption: relation={} ; derivation={:?} ; level={}",
        absorbed.pass.render(),
        absorbed.derivation,
        absorbed.certification.token()
    );
    assert_eq!(
        absorbed.pass.relation.coefficient(&combined.successor),
        Some(&BasePoly::base_pow(1)),
        "the shifted accumulator carries the ratio-B front"
    );
    assert_eq!(
        absorbed.pass.relation.coefficient(&combined.current),
        Some(&BasePoly::constant(-1)),
        "the combined accumulator is the current value"
    );
    assert_eq!(
        absorbed.pass.contribution.terms().len(),
        1,
        "the sole contribution is the decoded q*N product"
    );
    assert_eq!(
        absorbed
            .pass
            .contribution
            .coefficient(&absorbed.modulus_product),
        Some(&BasePoly::constant(1))
    );
    assert_eq!(
        absorbed.modulus_product,
        Quantity::Product(ProductTerm::new("x9", modulus.modulus.render())),
        "the product atom is the decoded multiplier x9 times the decoded modulus N"
    );
    assert_eq!(absorbed.multiplier, q);
    assert_eq!(absorbed.entry_carry, cancellation.entry_carry);
    let prologue_product = Quantity::Product(ProductTerm::new(
        cancellation.multiplier.render(),
        cancellation.modulus_limb.render(),
    ));
    assert_eq!(
        absorbed.origins.prologue.coefficient(&cancellation.z0),
        Some(&BasePoly::constant(1)),
        "the fed prologue limb names the decoded accumulator limb z0"
    );
    assert_eq!(
        absorbed.origins.prologue.coefficient(&prologue_product),
        Some(&BasePoly::constant(1)),
        "the fed prologue limb names the decoded multiplier times the decoded modulus limb"
    );
    assert_eq!(
        absorbed
            .origins
            .prologue
            .coefficient(&cancellation.entry_carry),
        Some(&BasePoly::base_pow(1).neg()),
        "the fed prologue limb produces the machine entry carry B*e"
    );
    assert!(
        !absorbed.pass.relation.mentions(&cancellation.entry_carry),
        "the entry carry e is internal to the absorbed pass: {}",
        absorbed.pass.render()
    );
    assert!(absorbed.matches_positional_composition(&first_limb));
    assert_eq!(absorbed.derivation, Derivation::Discovered);
    assert_eq!(
        absorbed.certification,
        CertificationLevel::CertifiedDerivation
    );
    assert!(absorbed.label.counts_as_certified_discovery());
    // The decoded combined pass still carries the entry pair and the outer
    // source; only the absorbed front is residual-free in `e`.
    assert!(recovered.contribution.mentions(&cancellation.entry_carry));
    assert!(recovered.relation.mentions(&Quantity::value("x13@0")));
    assert!(
        !absorbed.pass.relation.mentions(&Quantity::value("x13@0")),
        "the outer source R*x13@0 is placed by the outer weighted sum, not here: {}",
        absorbed.pass.render()
    );

    // The old unabsorbed form keeps `e` as an additive residual: it is not the
    // absorbed relation, and the same decoded origins cannot reproduce it.
    let mut unabsorbed_contribution = LinearEquation::zero();
    unabsorbed_contribution.add_term(absorbed.modulus_product.clone(), BasePoly::constant(1));
    unabsorbed_contribution.add_term(absorbed.entry_carry.clone(), BasePoly::constant(1));
    let unabsorbed = CombinedPass::build(
        combined.successor.clone(),
        combined.current.clone(),
        unabsorbed_contribution,
    );
    assert!(!unabsorbed.relation.same_as(&absorbed.pass.relation));
    assert_eq!(
        unabsorbed.contribution.coefficient(&absorbed.entry_carry),
        Some(&BasePoly::constant(1)),
        "without absorption the residual e survives: {}",
        unabsorbed.render()
    );
    assert_eq!(
        absorbed
            .pass
            .contribution
            .coefficient(&absorbed.entry_carry),
        None
    );
    assert_eq!(
        DiscoveryLabel::for_relation(&unabsorbed.relation).level(),
        CertificationLevel::DerivedCandidate
    );
    let mut claimed = absorbed.certificate.clone();
    claimed.result = CertificateEquation {
        label: "old unabsorbed pass B*Z' = Z + q*N + e".to_string(),
        terms: unabsorbed
            .relation
            .quantity_terms()
            .map(|(quantity, coefficient)| CertificateTerm {
                quantity: quantity.clone(),
                coefficient: coefficient.clone(),
            })
            .collect(),
    };
    let unabsorbed_refusal = claimed
        .check()
        .expect_err("the decoded origins must not reproduce the unabsorbed form");
    println!("old unabsorbed form refused: {unabsorbed_refusal}");
    assert!(matches!(
        unabsorbed_refusal,
        CertificateError::EliminatedStillInResult { .. }
    ));

    // T11.65.11 negative control on the decoded path: remove the prologue limb
    // from the fed origins.  The substitution no longer reproduces the absorbed
    // relation, so the construction is refused, never silently promoted.
    let refused = absorbed.without_prologue_limb();
    println!(
        "decoded prologue removed: relation={} ; derivation={:?} ; level={}",
        refused.pass.render(),
        refused.derivation,
        refused.certification.token()
    );
    match &refused.derivation {
        Derivation::Unchecked(reason) => println!("decoded prologue removal refused: {reason}"),
        other => panic!("the prologue-free origins must be refused, got {other:?}"),
    }
    assert_eq!(refused.certification, CertificationLevel::DerivedCandidate);
    assert!(!refused.label.counts_as_certified_discovery());
    assert!(refused.pass.relation.same_as(&absorbed.pass.relation));

    // Name the remaining top carry of the *completed* recurrence.  The inner
    // exit `R*x10@2` is gone (cancelled by the top-word store); what is left is
    // the outer accumulator frame `B*R*x14@2 - R*x14@0`, the guarded source
    // per-pass term `R*x13@0`, and the inner entry carries `c0 + x10@0`.  These
    // are named, never zeroed; re-using the outer transition here would
    // re-introduce the `R*x10@2` we just cancelled, so it is not used again.
    match close_top_carry(&completed_telescope, &[], Some(&power.quantity())) {
        Ok(closed) => {
            println!("completed top carry closed: {}", render(&closed.remaining));
        }
        Err(TopCarryRefusal::Unclosed { terms }) => {
            let joined = terms.join(" + ");
            assert!(
                !joined.contains("x10@2"),
                "the completed top carry no longer names the outer exit: {joined}"
            );
            assert!(
                joined.contains("x14@2") && joined.contains("x13@0"),
                "the surviving conjuncts are the outer frame and the source: {joined}"
            );
            println!("completed top carry unclosed (named): {joined}");
        }
    }

    // The completed telescope is labelled at its producer, still a
    // `DerivedCandidate`: the top-word framing removed the inner exit, but the
    // outer accumulator/source conjuncts remain unless the carry closes.
    let completed_labelled = completed_telescope.discovered();
    assert_eq!(
        completed_labelled.level(),
        CertificationLevel::DerivedCandidate
    );
    assert!(!completed_labelled.counts_as_accepted_proof());

    // (f) Close the top carries exactly, in the same `R` coordinates, with the
    //     outer transition relation (rank one).  The outer read `R*x10@2` and
    //     its `B*R*x14@2` partner are removed; what survives is named, not
    //     equated to zero.
    let closure = close_top_carry(
        &telescope,
        std::slice::from_ref(&outer.substituted),
        Some(&power.quantity()),
    );
    match &closure {
        Ok(closed) => {
            assert!(
                closed.closed && closed.remaining.is_zero(),
                "a claimed closure must have no remainder: {}",
                render(&closed.remaining)
            );
            println!("top carry closed: {}", render(&closed.remaining));
        }
        Err(TopCarryRefusal::Unclosed { terms }) => {
            // The surviving top carry is the inner exit boundary, named exactly:
            // `R*x10@X0 + R*c@X0 - c0 - x10@0`.  It is not equated to zero.
            assert!(
                terms.iter().any(|t| t.contains("x10@X0"))
                    && terms.iter().any(|t| t.contains("c@X0")),
                "the surviving top carry is the inner exit boundary: {terms:?}"
            );
            println!("top carry unclosed (named): {}", terms.join(" + "));
        }
    }

    // The emerged structure is the per-pass telescope, labelled at its producer
    // (`telescope_loop_carried`), not by this renderer.  It is a derived
    // candidate; the closed `B^i*Z_i = X + N*Q_i` is *not* claimed while the top
    // carry survives.
    let labelled = telescope.discovered();
    assert_eq!(labelled.level(), CertificationLevel::DerivedCandidate);
    assert_eq!(labelled.site, "telescope_loop_carried");
    assert_eq!(labelled.relation, telescope.relation);
    assert!(!labelled.counts_as_certified_discovery());
    assert!(!labelled.counts_as_accepted_proof());
    assert!(labelled.relation_digest().is_some());

    // Task 3: the generator `W*Z` is allowed alongside `W*C`, and the residual
    // picks.  A residual carrying only `W*Z` selects the shift value; one
    // carrying only `W*C` selects the register carry.  Neither is forced.
    let value_only = |carry_only: bool| {
        let mut relation = LinearEquation::zero();
        let atom = if carry_only {
            Quantity::value("C")
        } else {
            frame.current.clone()
        };
        relation.add_monomial(
            Monomial::product(&weighted.weight.quantity(), &atom),
            BasePoly::constant(1),
        );
        relation
    };
    let vres = value_only(false);
    let cres = value_only(true);
    assert_eq!(
        select_boundary_shape(
            &vres,
            &weighted.weight,
            &Quantity::value("C"),
            &frame.current
        ),
        Some(BoundaryShape::WeightedValue),
        "a residual carrying `W*Z` selects the shift value"
    );
    assert_eq!(
        select_boundary_shape(
            &cres,
            &weighted.weight,
            &Quantity::value("C"),
            &frame.current
        ),
        Some(BoundaryShape::WholePlusCarry),
        "a residual carrying `W*C` selects the register carry"
    );
    // For this frame the destination value is the carried one, so the residual
    // supports `W*Z`; the shift invariant is `W*Z - N*Q`.
    let shift_invariant = weighted_shift_invariant(
        &frame.current,
        &weighted.weight,
        &introduction.scalar,
        &introduction.ghost,
    );
    println!("shift invariant `W*Z - N*Q`: {}", render(&shift_invariant));

    // The per-pass shift frame emerges exactly: `B*Z' = Z + d*N + bracket`.  The
    // destination-array loop-carried frame `Z_{p+1} = Z'_p` substitutes into it,
    // and the combined accumulator `T = Z + R*C` then cancels the whole outer
    // `x14` frame.  The decoded `mul` truncates, so the entry pair `c0 + x10@0`
    // is the machine carry `e = z0*C_inv - u*n0`, not `z0*C_inv`; folding `e`
    // into `T` gives the exact target `B*T_{p+1} = T_p + n*d_p + B^K*a`.
    // Telescoping is the `OUTER_SHIFT_FOLD` instance
    // `B^N*T_N = T_0 + n*Q + R*A`.
    assert!(
        frame.relation.mentions(&frame.next) && !frame.relation.is_zero(),
        "the per-pass shift frame is a real relation"
    );
    println!(
        "boundary: potential `I = W*Z - N*Q` assembled with sign pinned by ResidualCancellation \
         (orientation {:?}, coefficient {}); the loop-carried array frame `Z_(p+1) = Z'_p` and \
         the top-word store register frame `B*Z_(p+1) = B*Z'_p + R*x10@2` emerged and cancelled the \
         outer exit `R*x10@2` exactly; the guarded source prefix `X_source = R * sum_p B^p src_p` \
         is a positional sum. The canonical completed per-pass bracket (derived from the relation, \
         not transcribed) is `R*x14@0 + R*x13@0 + c0 + x10@0 - B*R*x14@2`; the bracket reported \
         previously, `B*R*x14@2 - R*x14@0 - R*x13@0 - c0 - x10@0`, was its negation. The combined \
         accumulator `T = Z + R*C` (C the x14 carry) cancels the whole `x14` frame, giving \
         `B*T_(p+1) = T_p + d*N + R*x13@0 + (c0 + x10@0)`. The decoded `mul` truncates: with \
         `q = (z0*w) MOD B` and `u = (z0*w) DIV B`, the admitted inverse precondition gives the \
         machine entry carry `e = z0*C_inv - u*n0` (`z0 + q*n0 = B*e`), and the entry pair is \
         `c0 + x10@0 = e`. Folding `e` into `T` yields the exact target \
         `B*T_(p+1) = T_p + n*d_p + B^K*a`, and telescoping gives \
         `B^N T_N = T_0 + n*Q + R*A` (the `OUTER_SHIFT_FOLD` instance). The entry pair does not \
         vanish to zero: with `T = Z + B^K*C` alone the exact surviving term is \
         `e = z0*C_inv - u*n0`, not `z0*C_inv`.",
        potential.orientation,
        potential.coefficient.render(Base::Symbol)
    );
}

// The composed relation has a ratio-B carry pair and a unit-ratio digit/source
// pair; the front telescoper accepts neither as a unit front.  This pins the
// obstruction without manufacturing a hand-encoded fold.
#[test]
fn the_composed_inner_relation_is_not_a_unit_ratio_front() {
    let steps = montredc_steps();
    let plan = tekmerion::tools::arith_derive::decode_montredc(&steps)
        .expect("the ARM montredc shape decodes");
    let inner: Vec<Step> = steps
        .iter()
        .filter(|s| s.address >= plan.inner_head && s.address <= plan.inner_test)
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => panic!("the inner body must compose: {missing}"),
    };
    let relation = &composed.relation;

    // The carry pair has a positional ratio: the after coefficient is `B` times
    // the before coefficient and they are opposite in sign only after scaling.
    let carry_after = Quantity::value("x10@2");
    let carry_before = Quantity::value("x10@0");
    let after = relation
        .coefficient(&carry_after)
        .expect("the carry after-version is present");
    let before = relation
        .coefficient(&carry_before)
        .expect("the carry before-version is present");
    assert_eq!(
        after,
        &before.scale(-1).mul(&BasePoly::base_pow(1)),
        "the carry pair is `+B*c' - c`, a ratio-B front: {} vs {}",
        after.render(Base::Symbol),
        before.render(Base::Symbol)
    );

    // The digit/source pair has unit ratio and opposite signs, but it is not a
    // carried value: `x11@0` is a memory reload and `x11@2` is the stored digit.
    let digit = relation
        .coefficient(&Quantity::value("x11@2"))
        .expect("the stored digit is present");
    let source = relation
        .coefficient(&Quantity::value("x11@0"))
        .expect("the reloaded source is present");
    assert_eq!(
        digit,
        &source.scale(-1),
        "the digit/source pair has unit ratio, so a literal front rule would telescope it"
    );
    println!("carry pair ratio B and digit/source unit pair confirmed");
}

// The mechanism *would* consume the per-pass residual `n*W*d` (the coefficient is
// read from the residual and the correction is `n*Q`). This is a constructed
// residual, explicitly not a discovered one: the decoded recurrence could not be
// summed (previous test), so no such residual was produced by the pipeline.
#[test]
fn the_weighted_sum_introduction_would_close_the_constructed_residual() {
    let plan = tekmerion::tools::arith_derive::decode_montredc(&montredc_steps())
        .expect("the ARM montredc shape decodes");
    let weight =
        ExponentialGhost::for_index_expression(&plan.outer_counter, 1).expect("a symbolic index");
    let atom = Quantity::value(&plan.multiplier);

    // CONSTRUCTED residual `n * W * d` (the document / modulus value `n` is an
    // atom here). It is not claimed to be derived from the decoded steps.
    let mut residual = LinearEquation::zero();
    residual.add_monomial(
        Monomial::from_factors(vec![Quantity::value("n"), weight.quantity(), atom.clone()]),
        BasePoly::constant(1),
    );
    let coefficient_region = RegionDefinitions::new(0, 64).declare("n", 1, 0);
    let introduction = introduce_weighted_sum(&residual, &weight, &atom, &plan.length, |factor| {
        classify_factor(&coefficient_region, factor)
    })
    .expect("the constructed residual has the c*W*q shape");
    assert_eq!(introduction.coefficient, Monomial::of(Quantity::value("n")));
    assert_eq!(
        introduction.generator,
        Monomial::product(&Quantity::value("n"), &introduction.ghost.quantity())
    );

    let invariant = weighted_sum_invariant(
        &Quantity::value("Z"),
        &weight,
        &Quantity::value("C"),
        &Quantity::value("X"),
        Some(&Quantity::value("n")),
        &introduction.ghost,
    );
    println!(
        "CONSTRUCTED residual (not discovered): {}",
        render(&residual)
    );
    println!(
        "CONSTRUCTED correction n*Q: {}",
        introduction.generator.render()
    );
    println!(
        "CONSTRUCTED invariant Z + W*C - X - n*Q: {}",
        render(&invariant)
    );
    assert_eq!(
        invariant.coefficient_of(&Monomial::from_factors(vec![
            Quantity::value("n"),
            introduction.ghost.quantity(),
        ])),
        Some(&BasePoly::constant(-1))
    );
}

// A guard test: the exposed plan's symbolic weight and the weighted sum are
// distinct typed atoms. `B^j * P` (a WeightedAtom) is not `W*P` (a product of
// the ghost and the atom), which is why the coarsening step refuses to regroup a
// symbolic weight inside a weighted atom.
#[test]
fn a_symbolic_weighted_atom_is_not_a_ghost_product() {
    let atom = Quantity::value("d");
    let weighted_atom = atom.clone().weighted(SymbolicWeight::symbolic("j"));
    let weight =
        ExponentialGhost::for_index_expression("j", 1).expect("a symbolic index admits a ghost");
    let product = Monomial::product(&weight.quantity(), &atom);
    assert_ne!(
        Monomial::of(weighted_atom),
        product,
        "B^j*d and W*d are distinct typed keys until the ghost is introduced"
    );
}

// ---------------------------------------------------------------------------
// T11.59.7.1 — generated unrolled inner Montgomery window
// ---------------------------------------------------------------------------

/// Duplicate the inner Montgomery window (head `0xa4` through the trailing
/// `add x8, x8, #1` at `0xc8`) `k` times, re-addressing the tail and retargeting
/// every branch that crosses the insertion point.  The result carries a clean
/// `k`-copy inner body with one shared `sub`/`cbnz` count test, so the decoder's
/// unroll factor and `B^k` weight can be checked from the generated stream.
/// (The stream models complete windows: a guarded/remainder unroll for arbitrary
/// trip counts is future work.)
fn unrolled_montredc_steps(k: usize) -> Vec<Step> {
    let base = montredc_steps();
    let head = base
        .iter()
        .position(|step| step.address == 0xa4)
        .expect("the inner head is at 0xa4");
    let window_end = base
        .iter()
        .position(|step| step.address == 0xc8 && step.mnemonic == "add")
        .expect("the inner window ends with `add x8, x8, #1` at 0xc8");
    let insertion = base[window_end + 1].address;
    let window: Vec<Step> = base[head..=window_end].to_vec();
    let delta = ((k - 1) * window.len() * 4) as i64;

    let retarget = |operand: &str| -> String {
        let mut parts = operand.split_whitespace();
        let Some(target) = parts.next() else {
            return operand.to_string();
        };
        let Some(body) = target.strip_prefix("0x") else {
            return operand.to_string();
        };
        let Ok(value) = i64::from_str_radix(body, 16) else {
            return operand.to_string();
        };
        let label: String = parts.collect::<Vec<_>>().join(" ");
        let shifted = if value >= insertion {
            value + delta
        } else {
            value
        };
        if label.is_empty() {
            format!("0x{shifted:x}")
        } else {
            format!("0x{shifted:x} {label}")
        }
    };

    let mut steps: Vec<Step> = Vec::new();
    for step in &base[..head] {
        let mut copy = step.clone();
        copy.operands = copy
            .operands
            .iter()
            .map(|operand| retarget(operand))
            .collect();
        steps.push(copy);
    }
    let mut address = base[head].address;
    for _ in 0..k {
        for step in &window {
            let mut copy = step.clone();
            copy.address = address;
            address += 4;
            copy.operands = copy
                .operands
                .iter()
                .map(|operand| retarget(operand))
                .collect();
            steps.push(copy);
        }
    }
    for step in &base[window_end + 1..] {
        let mut copy = step.clone();
        copy.address += delta;
        copy.operands = copy
            .operands
            .iter()
            .map(|operand| retarget(operand))
            .collect();
        steps.push(copy);
    }
    for (i, step) in steps.iter_mut().enumerate() {
        step.index = i + 1;
    }
    steps
}

#[test]
fn the_unrolled_inner_montredc_window_decodes_with_k_two() {
    let steps = unrolled_montredc_steps(2);
    let plan = tekmerion::tools::arith_derive::decode_montredc(&steps)
        .expect("the two-copy inner Montgomery window decodes");
    assert_eq!(plan.unroll_factor, 2);
    assert_eq!(
        plan.limb_stride, 2,
        "the inner invariant advances by two limbs, weight B^2, not B"
    );
    assert_eq!(plan.copy_offsets, vec![0, 10], "a window is ten steps");
    assert_eq!(plan.copy_load_steps.len(), 2);
    assert_eq!(plan.inner_head, 0xa4);
    assert_eq!(plan.inner_test, 0xf4, "the shared test shifted by 0x28");
    // The single-copy stream still decodes with k=1, unchanged.
    let single = tekmerion::tools::arith_derive::decode_montredc(&montredc_steps())
        .expect("the single-copy stream still decodes");
    assert_eq!(single.unroll_factor, 1);
    assert_eq!(single.limb_stride, 1);
    assert_eq!(single.copy_offsets, vec![0]);
}

#[test]
fn a_disagreeing_unrolled_montredc_window_is_refused() {
    let mut steps = unrolled_montredc_steps(2);
    let second_head = steps
        .iter()
        .position(|step| step.address == 0xa4 + 40)
        .expect("the second copy starts at 0xcc");
    // A window is ten steps; the trailing `add x8, x8, #1` is the last one.
    assert_eq!(steps[second_head + 9].mnemonic, "add");
    steps[second_head + 9].operands[2] = "#0x2".to_string();
    let reason = tekmerion::tools::arith_derive::decode_montredc_detailed(&steps)
        .expect_err("a disagreeing window must be refused");
    assert!(
        reason.contains("inner window 1 differs from window 0 at relative step 9"),
        "the refusal names the copy and step: {reason}"
    );
    assert_eq!(
        tekmerion::tools::arith_derive::decode_montredc(&steps),
        None
    );
}

#[test]
fn a_misaligned_unrolled_montredc_window_is_refused() {
    let mut steps = unrolled_montredc_steps(2);
    let second_head = steps
        .iter()
        .position(|step| step.address == 0xa4 + 40)
        .expect("the second copy starts at 0xcc");
    let mut nop = steps[second_head].clone();
    nop.mnemonic = "nop".to_string();
    nop.operands.clear();
    steps.insert(second_head, nop);
    let reason = tekmerion::tools::arith_derive::decode_montredc_detailed(&steps)
        .expect_err("a misaligned window must be refused");
    assert!(
        reason.contains("partial or misaligned copy"),
        "the refusal names the misalignment: {reason}"
    );
    assert_eq!(
        tekmerion::tools::arith_derive::decode_montredc(&steps),
        None
    );
}

// T11.62.1: the Montgomery top carry is instantiated in the range engine and
// refused with the exact goal the discovery pipeline printed.  The refusal is
// typed: the missing premise is the destination-array loop-carried frame and
// the outer boundary, not the inverse precondition (which the entry carries
// consume separately, T11.62.4.1).
#[test]
fn the_range_engine_refuses_the_montgomery_top_carry_with_its_exact_goal() {
    let mut mont = montgomery_top_carry(64);
    assert!(!mont.depends_on_inverse_precondition);
    let mut obligation = mont.top_carry.clone();
    match mont.engine.close(&mut obligation) {
        RangeAnswer::Refused(refusal) => {
            assert_eq!(refusal.kind, RefusalKind::MissingConservationPremise);
            assert!(
                refusal.exact_goal.contains("B*R*x14@2") && refusal.exact_goal.contains("x13@0"),
                "the exact top-carry goal is recorded: {refusal:?}"
            );
        }
        other => panic!("the Montgomery top carry is not closed: {other:?}"),
    }
}

// T11.64.2 — the prologue limb is absorbed into the inner fold and the result is
// promoted, live, to the project's first `CertifiedDerivation`.  This is the
// external view of the construction the unit tests exercise:
// `FirstLimbComposition::absorb_prologue` builds the four decoded originals,
// certifies the substitution with the elimination checker, and promotes only
// when it replays exactly.
#[test]
fn the_montgomery_prologue_is_absorbed_and_promoted_to_a_certified_derivation() {
    use tekmerion::tools::arith_derive::{
        relation_digest, Derivation, DiscoveryLabel, ProductTerm, ELIMINATION_CHECKER_IDENTITY,
        MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
    };

    let pre = InversePrecondition::admit(Quantity::value("n0"), Quantity::value("w"));
    let cancellation = EntryCancellation::derive(
        &pre,
        Quantity::value("z0"),
        Quantity::value("q"),
        Quantity::value("u"),
        Quantity::value("low"),
        Quantity::value("high"),
        Quantity::value("c0"),
    );
    let composition = cancellation.first_limb_composition(
        Quantity::value("Z"),
        Quantity::value("Z_next"),
        Quantity::value("N"),
        Quantity::value("Z_hi"),
        Quantity::value("n_hi"),
    );

    let absorbed = composition.absorb_prologue();
    let qn = Quantity::Product(ProductTerm::new("q", "N"));

    // The relation is exactly `B*Z' - Z - q*N = 0`.
    assert_eq!(
        absorbed
            .pass
            .relation
            .coefficient(&Quantity::value("Z_next")),
        Some(&BasePoly::base_pow(1))
    );
    assert_eq!(
        absorbed.pass.relation.coefficient(&Quantity::value("Z")),
        Some(&BasePoly::constant(-1))
    );
    assert_eq!(absorbed.pass.contribution.terms().len(), 1);
    assert_eq!(
        absorbed.pass.contribution.coefficient(&qn),
        Some(&BasePoly::constant(1))
    );
    assert_eq!(absorbed.modulus_product, qn);
    // The prologue carry e is internal and does not appear.
    assert!(!absorbed.pass.relation.mentions(&Quantity::value("e_entry")));
    // The source term is placed by the outer weighted sum, not here.
    assert!(!absorbed.pass.relation.mentions(&Quantity::value("R")));

    // Live promotion through the elimination checker's witness.
    assert_eq!(absorbed.derivation, Derivation::Discovered);
    assert_eq!(
        absorbed.certification,
        CertificationLevel::CertifiedDerivation
    );
    assert_eq!(
        absorbed.label.level(),
        CertificationLevel::CertifiedDerivation
    );
    assert_eq!(
        absorbed.label.evidence().level(),
        CertificationLevel::CertifiedDerivation
    );
    assert!(absorbed.label.evidence().algebraic().is_some());
    let kernel = absorbed
        .label
        .evidence()
        .algebraic()
        .and_then(|stage| stage.kernel())
        .expect("the promotion records the MONT_PROLOGUE_FOLD kernel witness");
    assert_eq!(kernel.theorem(), "MONT_PROLOGUE_FOLD");
    assert_eq!(
        kernel.statement_digest(),
        MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
        "the witness carries the committed statement digest"
    );
    assert_eq!(
        kernel.instantiation_relation(),
        relation_digest(&absorbed.pass.relation),
        "the witness binds the theorem to this per-pass relation"
    );
    assert!(absorbed.label.is_fully_bound());
    assert_eq!(
        absorbed.label.checker_identity(),
        Some(ELIMINATION_CHECKER_IDENTITY)
    );
    assert!(absorbed.label.counts_as_certified_discovery());
    assert!(!absorbed.label.counts_as_accepted_proof());
    assert_eq!(absorbed.fact.id, "MONT_PROLOGUE_FOLD");

    // Without absorption the entry carry survives as a residual, the relation
    // differs, and a bare candidate is not certified.
    let mut contribution = LinearEquation::zero();
    contribution.add_term(absorbed.modulus_product.clone(), BasePoly::constant(1));
    contribution.add_term(absorbed.entry_carry.clone(), BasePoly::constant(1));
    let unabsorbed = CombinedPass::build(
        Quantity::value("Z_next"),
        Quantity::value("Z"),
        contribution,
    );
    assert!(!unabsorbed.relation.same_as(&absorbed.pass.relation));
    assert_eq!(
        unabsorbed.contribution.coefficient(&absorbed.entry_carry),
        Some(&BasePoly::constant(1))
    );
    assert_eq!(
        DiscoveryLabel::for_relation(&unabsorbed.relation).level(),
        CertificationLevel::DerivedCandidate
    );
}

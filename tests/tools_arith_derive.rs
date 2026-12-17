//! Tests for the derived arithmetic invariant (T11.5.2, T11.6.1, T11.6.2).
//!
//! These exercise the typed layer that replaced the fixed `format!` strings in
//! the three arithmetic renderers.  The archived text is kept here, in the
//! test, as the fixture the renderer must reproduce byte for byte.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};
use tekmerion::tools::arith_derive::RangeBound;
use tekmerion::tools::arith_derive::{
    accepted_proof_count, algebraic_certification_count, certified_discovery_count,
    machine_semantic_certification_count, relation_digest, CertificationLevel, Derivation,
    DerivationRecord, DiscoveryLabel, KernelWitness, PromotionRefusal,
    MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
};
use tekmerion::tools::arith_derive::{
    assess_window, terminal_carry_max, DiagonalExtent, RangeFact, RangeObligation, RangeReplay,
    SymbolTable, SymbolicExpr, WindowAssessment, WindowVerdict,
};
use tekmerion::tools::arith_derive::{
    compose_body, compose_body_general, compose_outer, compose_steps, derive_overflow_correction,
    derive_return_transition, discover_primitive_correction, expose_stored_limb_front, lift_body,
    lift_step, reduce_residual, solve_correction_channels, state_effects, sum_over_bound,
    sum_over_bound_with_region, telescope_iterations, transition_difference, widening_products,
    AccumulatorWindow, Arch, Arrays, Atom, Base, BasePoly, BodyComposition, BoundDirection,
    BoundRefusal, CarryOrigin, CarryTerm, CarryValue, CertificateEquation, CertificateError,
    CertifiedFact, CertifiedFactSet, CompositionRefusal, CorrectionChannel, CorrectionOutcome,
    CounterInitial, Discharge, DischargedObligation, ExactInt, ExitBound, Expr, FactOrigin,
    IndexVar, IndexedExpr, InitialCarry, InitialisationObligation, InvarianceFact, InvariantTerm,
    KernelLemma, LiftRefusal, LimbIndex, LinearEquation, LoopBound, LoopDomainCertificate,
    LoopDomainRefusal, MultiChannelInvariant, ObligationId, ObligationRefusal,
    OuterCompositionRefusal, OuterIndexRelation, OuterLoopContract, OuterPremise,
    OverflowElimination, ProductChannels, ProductReconstruction, ProductSemantics, ProductTerm,
    ProgramIdentity, ProgramPointId, PropositionSource, Quantity, RangeCondition, RangeEvidence,
    RegionWrites, SemanticContextId, SemanticTransition, SideCondition, SignedProductSign,
    StateEffectKind, StateExpression, StateVersionId, StepEquation, StoredLimbFrontRefusal,
    SumDomain, Summation, SummationObligation, SummationRefusal, ValueTerm, ZeroCarryRefusal,
    ZeroCarryWitness,
};
// T11.91.4: typed induction-obligation routing.
use tekmerion::tools::arith_derive::{
    entry_words_zeroed, inner_operand_indices, render_kernel_steps, render_positional_relation,
    x86_inner_operand_arrays, ArrayRole, BodyDecomposition, IndexExpr, KernelPlan,
    PositionalRefusal, PositionalRelation, PositionalRole, PositionalSum, ProgramPoint,
    RegisterRole, StateRoleMap,
};
use tekmerion::tools::arith_derive::{
    identify_obligation, padown_obligations, route_obligation, select_obligation,
    BoundaryCondition, InductionContext, InductionObligation, ObligationRouteError,
    ObligationState,
};
use tekmerion::tools::arith_derive::{
    EngineBound, EngineRangeObligation, Poly, RangeAnswer, RangeEngine, RangeSubject,
};
use tekmerion::tools::arith_derive::{
    EntryCancellation, InversePrecondition, RelationalRelation, SymbolicWeight, WeightedLimbSum,
    WeightedSumGhost,
};
use tekmerion::tools::derive::{Form, Step};
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::shape::analyze_loop;
use tekmerion::tools::proof_ir::{Bound, CarryEncoding, MemoryRegion, ProofObligation};
use tekmerion::tools::verdict::{adjudicate, CheckedVerdict, ExpectedTheorem};

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn step(mnemonic: &str, operands: &[&str]) -> Step {
    Step::new(
        1,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    )
}

fn arrays() -> Arrays<'static> {
    Arrays {
        a: "a",
        b: "b",
        z: "z",
    }
}

/// The zero initial carry as the anchors establish it: a validated witness over
/// the typed preamble initialisation obligation (`c_0 = 0`).
fn proved_zero() -> InitialCarry {
    InitialCarry::Established(preamble_witness())
}

fn preamble_witness() -> ZeroCarryWitness {
    let obligation =
        ProofObligation::preamble_zero_carry("CF", 1, MemoryRegion::limbs("z", Bound::Zero));
    ZeroCarryWitness::from_preamble_obligation(
        &obligation,
        ProgramPointId::preamble(),
        StateVersionId::initial(),
    )
    .expect("the typed preamble obligation establishes c_0 = 0")
}

const KERNEL_OBJECT: &str = "69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1";

/// A checked verdict for the initialisation obligation's canonical proposition.
fn initialisation_verdict(init: &InitialisationObligation) -> CheckedVerdict {
    let conclusion = init.proposition_digest();
    let context = SemanticContextId::of_initialisation(init);
    let transcript = format!(
        "===VERDICT=== status=checked theorem=PREAMBLE_ZERO_CONFIRMED \
         conclusion_sha256={} hyp=0 frees=0 axiom_mask=1,2,3 \
         object_sha256={KERNEL_OBJECT}\n",
        conclusion.as_str()
    );
    let expected = ExpectedTheorem::new(
        "PREAMBLE_ZERO_CONFIRMED",
        conclusion.as_str(),
        KERNEL_OBJECT,
    )
    .with_source(context.as_str());
    adjudicate(Some(0), true, &transcript, &expected, b"preamble answer")
        .expect("a checked verdict")
}

/// A witness minted from a real `CheckedVerdict` (the kernel-checked path).
fn kernel_witness() -> ZeroCarryWitness {
    let boundary = ProgramPointId::preamble();
    let state = StateVersionId::initial();
    let obligation = ObligationId::preamble_initialization();
    let init = InitialisationObligation::new(boundary.clone(), state.clone());
    let verdict = initialisation_verdict(&init);
    ZeroCarryWitness::from_checked_verdict(&verdict, obligation, boundary, state)
        .expect("the verdict binds the declared obligation/boundary/state")
}

fn arm_add() -> StepEquation {
    lift_step(Arch::Arm, &[step("adcs", &["x4", "x4", "x8"])]).expect("adcs lifts")
}

fn arm_sub() -> StepEquation {
    lift_step(Arch::Arm, &[step("sbcs", &["x6", "x6", "x3"])]).expect("sbcs lifts")
}

fn x86_add() -> StepEquation {
    lift_step(Arch::X86, &[step("adc", &["rcx", "r9"])]).expect("adc lifts")
}

#[test]
fn the_lift_of_an_adcs_step_is_the_carry_recurrence() {
    let equation = arm_add();
    assert_eq!(equation.form, Form::Add);
    assert_eq!(equation.result, "x4");
    assert_eq!(equation.left, "x4");
    assert_eq!(equation.right, "x8");
    assert_eq!(
        equation
            .carry_in
            .as_ref()
            .expect("the recurrence reads a carry")
            .register,
        "CF"
    );
    assert_eq!(
        equation
            .carry_in
            .as_ref()
            .expect("the recurrence reads a carry")
            .encoding,
        CarryEncoding::BooleanFlag,
        "ARM ADCS stores the carry directly, so the mathematical carry is the flag"
    );
    // The carry-out is the same flag the next iteration consumes: the loop is a
    // carry recurrence.
    assert_eq!(equation.carry_out, equation.carry_in);
    assert_eq!(
        equation.recurrence().lhs,
        vec![
            tekmerion::tools::arith_derive::Role::Result,
            tekmerion::tools::arith_derive::Role::CarryOut,
        ]
    );
    assert_eq!(
        equation.recurrence().rhs,
        vec![
            tekmerion::tools::arith_derive::Role::Left,
            tekmerion::tools::arith_derive::Role::Right,
            tekmerion::tools::arith_derive::Role::CarryIn,
        ]
    );
}

#[test]
fn summation_yields_the_weighted_invariant() {
    let equation = arm_add();
    // Sum j = 0,1,2 and telescope: the boundary is B^3 c_3, the initial c_0 = 0
    // is dropped.
    let sum = equation.sum(proved_zero(), Expr::var("3"), &arrays());
    let expected = InvariantTerm {
        lhs: vec![
            Atom::WeightedCarry {
                exponent: Expr::var("3"),
                carry: CarryValue::Encoded {
                    register: "CF".to_string(),
                    encoding: CarryEncoding::BooleanFlag,
                },
            },
            Atom::BignumFromMemory {
                pointer: "z".to_string(),
                count: Expr::var("3"),
            },
        ],
        rhs: vec![
            Atom::LowDigits {
                array: "a".to_string(),
                count: Expr::var("3"),
            },
            Atom::LowDigits {
                array: "b".to_string(),
                count: Expr::var("3"),
            },
        ],
    };
    assert_eq!(sum, expected);
}

#[test]
fn the_rendered_invariant_is_byte_identical_to_the_previous_text() {
    let idx = "i";
    let arrays = arrays();

    // The old renderer, preserved verbatim as the fixture.  These are the
    // strings the three closes emitted before the term became typed.
    let old_arm_add = format!(
        "2 EXP (64 * ({idx})) * bitval(read CF s) + bignum_from_memory(z,{idx}) s = lowdigits a ({idx}) + lowdigits b ({idx})"
    );
    let old_arm_sub = format!(
        "2 EXP (64 * ({idx})) * bitval(~read CF s) + lowdigits a ({idx}) = bignum_from_memory(z,{idx}) s + lowdigits b ({idx})"
    );
    let old_x86_add = format!(
        "2 EXP (64 * ({idx})) * bitval(read CF s) + bignum_from_memory(z,{idx}) s = lowdigits a ({idx}) + lowdigits b ({idx})"
    );

    assert_eq!(
        arm_add()
            .sum(proved_zero(), Expr::var(idx), &arrays)
            .render(),
        old_arm_add,
        "ARM addition close"
    );
    assert_eq!(
        arm_sub()
            .sum(proved_zero(), Expr::var(idx), &arrays)
            .render(),
        old_arm_sub,
        "ARM subtraction close"
    );
    assert_eq!(
        x86_add()
            .sum(proved_zero(), Expr::var(idx), &arrays)
            .render(),
        old_x86_add,
        "x86 addition close"
    );
}

#[test]
fn a_subtraction_chain_lifts_to_the_borrow_form() {
    let arm = arm_sub();
    assert_eq!(arm.form, Form::Sub);
    assert_eq!(
        arm.carry_in
            .as_ref()
            .expect("the recurrence reads a carry")
            .encoding,
        CarryEncoding::InvertedBooleanFlag,
        "ARM SBCS stores no-borrow, so the mathematical borrow is bitval(~C)"
    );

    let x86 = lift_step(Arch::X86, &[step("sbb", &["rax", "rcx"])]).expect("sbb lifts");
    assert_eq!(x86.form, Form::Sub);
    assert_eq!(
        x86.carry_in
            .as_ref()
            .expect("the recurrence reads a carry")
            .encoding,
        CarryEncoding::BooleanFlag,
        "x86 CF after SBB is the borrow itself"
    );
    assert_ne!(
        arm.carry_in
            .as_ref()
            .expect("the recurrence reads a carry")
            .encoding,
        x86.carry_in
            .as_ref()
            .expect("the recurrence reads a carry")
            .encoding,
        "the two architectures encode the borrow differently"
    );

    // The mask case: `sbb rax,rax` materialises the borrow as an all-ones mask,
    // which the routine later negates.  The lift records `MaskThenNegate`.
    let masked = lift_step(
        Arch::X86,
        &[step("sbb", &["rax", "rcx"]), step("sbb", &["rax", "rax"])],
    )
    .expect("sbb with a materialisation lifts");
    assert_eq!(
        masked
            .word
            .expect("the materialisation is recorded")
            .encoding,
        CarryEncoding::MaskThenNegate { width: 64 }
    );

    // And the rendered subtraction is the archived borrow orientation.
    let old_arm_sub = "2 EXP (64 * (i)) * bitval(~read CF s) + lowdigits a (i) = bignum_from_memory(z,i) s + lowdigits b (i)".to_string();
    assert_eq!(
        arm.sum(proved_zero(), Expr::var("i"), &arrays()).render(),
        old_arm_sub
    );
}

#[test]
fn an_empty_classification_is_a_typed_refusal_not_a_guess() {
    // No arithmetic transition at all.
    assert_eq!(
        lift_step(Arch::Arm, &[]),
        Err(LiftRefusal::NoArithmeticStep)
    );

    // A value add that does not read the carry is not a recurrence.
    assert_eq!(
        lift_step(Arch::Arm, &[step("add", &["x4", "x4", "x8"])]),
        Err(LiftRefusal::NoArithmeticStep)
    );

    // A carry read that nothing writes cannot be threaded around the loop.
    assert_eq!(
        lift_step(Arch::Arm, &[step("adc", &["x4", "x4", "x8"])]),
        Err(LiftRefusal::NoCarryFlag)
    );

    // Two carry links with different forms are ambiguous; refuse rather than
    // pick one.
    assert_eq!(
        lift_step(
            Arch::Arm,
            &[
                step("adcs", &["x4", "x4", "x8"]),
                step("sbcs", &["x5", "x5", "x9"]),
            ],
        ),
        Err(LiftRefusal::AmbiguousForm { candidates: 2 })
    );
}

// T11.17.1: two same-form carry writers are not one transition.  With
// `adcs x4,x4,x8` and `adcs x5,x5,x9` the true transition may produce two
// output limbs and several carries; silently selecting the first is the defect.
#[test]
fn two_independent_carry_writers_are_not_reduced_to_one() {
    let body = vec![
        step("adcs", &["x4", "x4", "x8"]),
        step("adcs", &["x5", "x5", "x9"]),
    ];
    match lift_step(Arch::Arm, &body) {
        Err(LiftRefusal::AmbiguousCarryWriter { candidates }) => {
            assert_eq!(candidates, 2, "both carry writers are candidates");
        }
        Ok(equation) => panic!(
            "two independent carry writers must be refused, not reduced to one: lifted {equation:?}"
        ),
        Err(other) => panic!("expected a typed carry-writer ambiguity, got {other:?}"),
    }
}

// T11.19.5 / T11.20.1: a *requested* zero is not a *proved* zero.  With no
// establishing witness (`Unestablished`), the general relation `Z_i + B^i c_i =
// A_i + D_i + c_0` retains the boundary term.
#[test]
fn an_unvalidated_obligation_retains_the_initial_boundary() {
    let equation = arm_add();
    let carry = CarryValue::from_term(
        equation
            .carry_in
            .as_ref()
            .expect("the recurrence reads a carry"),
    );
    let retained = equation.sum_with_initial(
        carry,
        InitialCarry::Unestablished,
        Expr::var("i"),
        &arrays(),
    );
    let rendered = retained.render();
    assert!(
        rendered.contains("c_0"),
        "a zero carry with no validated witness must retain the boundary term: {rendered}"
    );
    // Retaining the boundary term must not disturb the left side.
    assert_eq!(
        retained.lhs,
        equation.sum(proved_zero(), Expr::var("i"), &arrays()).lhs,
        "the retained term belongs on the right side"
    );
}

// T11.19.5 / T11.20.1, anchor-preserving path: a *validated* witness over the
// typed preamble initialisation obligation establishes `c_0 = 0`, so the term
// is omitted and the rendered invariant is byte-identical to the anchors.
#[test]
fn a_validated_witness_omits_the_initial_boundary() {
    let equation = arm_add();
    let carry = CarryValue::from_term(
        equation
            .carry_in
            .as_ref()
            .expect("the recurrence reads a carry"),
    );
    let proved = equation.sum_with_initial(carry, proved_zero(), Expr::var("i"), &arrays());
    let rendered = proved.render();
    assert!(
        !rendered.contains("c_0"),
        "c_0 = 0 is established by a validated witness, so it is omitted: {rendered}"
    );
    assert_eq!(
        rendered,
        equation
            .sum(proved_zero(), Expr::var("i"), &arrays())
            .render(),
        "the validated-witness path is the existing anchor rendering"
    );
    // The witness records structural provenance, not a kernel verdict.
    assert!(!preamble_witness().is_kernel_checked());
}

// T11.20.1: a witness cannot be minted from an obligation that does not state
// `c_0 = 0`.  A hand-constructed (or mis-pointed) obligation is refused, and
// `InitialCarry` has no variant that accepts a raw obligation string.
#[test]
fn a_hand_constructed_zero_carry_witness_is_rejected() {
    // A non-preamble phase is refused.
    let mut relation = tekmerion::tools::proof_ir::Relation::new(
        tekmerion::tools::proof_ir::RelationKind::Equality,
    );
    relation
        .initial
        .push(tekmerion::tools::proof_ir::LimbTerm::new(
            1,
            tekmerion::tools::proof_ir::Weight::One,
            tekmerion::tools::proof_ir::ValueRef::Carried {
                register: "CF".to_string(),
                index: "0".to_string(),
            },
        ));
    let wrong_phase = ProofObligation::Initialization {
        phase: tekmerion::tools::proof_ir::Phase::Main,
        establishes: relation.clone(),
        region: MemoryRegion::limbs("z", Bound::Zero),
    };
    assert_eq!(
        ZeroCarryWitness::from_preamble_obligation(
            &wrong_phase,
            ProgramPointId::preamble(),
            StateVersionId::initial(),
        ),
        Err(ZeroCarryRefusal::WrongPhase {
            found: "main".to_string()
        })
    );

    // A preamble obligation whose established relation is not exactly `c_0 = 0`
    // is refused: an empty relation, or one carrying a spurious body term.
    let empty = ProofObligation::Initialization {
        phase: tekmerion::tools::proof_ir::Phase::Preamble,
        establishes: tekmerion::tools::proof_ir::Relation::new(
            tekmerion::tools::proof_ir::RelationKind::Equality,
        ),
        region: MemoryRegion::limbs("z", Bound::Zero),
    };
    assert_eq!(
        ZeroCarryWitness::from_preamble_obligation(
            &empty,
            ProgramPointId::preamble(),
            StateVersionId::initial(),
        ),
        Err(ZeroCarryRefusal::RelationNotZero)
    );

    // A body term makes the relation something other than `c_0 = 0`.
    let mut spurious = relation;
    spurious
        .terms
        .push(tekmerion::tools::proof_ir::LimbTerm::new(
            1,
            tekmerion::tools::proof_ir::Weight::One,
            tekmerion::tools::proof_ir::ValueRef::Const(1),
        ));
    let not_zero = ProofObligation::Initialization {
        phase: tekmerion::tools::proof_ir::Phase::Preamble,
        establishes: spurious,
        region: MemoryRegion::limbs("z", Bound::Zero),
    };
    assert_eq!(
        ZeroCarryWitness::from_preamble_obligation(
            &not_zero,
            ProgramPointId::preamble(),
            StateVersionId::initial(),
        ),
        Err(ZeroCarryRefusal::RelationNotZero)
    );
}

// T11.19.4: several instructions writing the same destination are not one
// transition.  In `adcs x4,x4,x8; adcs x4,x4,x9` the first writes `x4` and a
// carry, and the second consumes both; selecting the last writer silently
// drops the first equation.  The lift must refuse with a typed reason rather
// than return a single equation.
#[test]
fn a_repeated_destination_composes_or_refuses() {
    let body = vec![
        step("adcs", &["x4", "x4", "x8"]),
        step("adcs", &["x4", "x4", "x9"]),
    ];
    match lift_step(Arch::Arm, &body) {
        Err(LiftRefusal::RepeatedDestination { register, writers }) => {
            assert_eq!(register, "X4", "the repeated destination is named");
            assert_eq!(writers, 2, "both writers are counted");
        }
        Ok(equation) => panic!(
            "a repeated destination must not silently return one equation: lifted {equation:?}"
        ),
        Err(other) => panic!("expected a typed repeated-destination refusal, got {other:?}"),
    }
}

// T11.17.4: `sbb rax,rax` is `-CF`, i.e. the all-ones borrow mask.
#[test]
fn sbb_r_r_materialises_a_mask() {
    let equation =
        lift_step(Arch::X86, &[step("sbb", &["rax", "rax"])]).expect("sbb rax,rax lifts");
    assert_eq!(equation.form, Form::Sub);
    let word = equation
        .word
        .expect("sbb rax,rax materialises a borrow mask");
    assert_eq!(
        word.encoding,
        CarryEncoding::MaskThenNegate { width: 64 },
        "the materialised borrow is a mask the routine later negates"
    );
}

// T11.17.4: `sbb rax,rbx` is `rax - rbx - CF`, an ordinary digit subtraction.
// Recognising it as a mask from the mnemonic alone is the defect.
#[test]
fn sbb_r_other_is_a_subtraction_not_a_mask() {
    let equation =
        lift_step(Arch::X86, &[step("sbb", &["rax", "rbx"])]).expect("sbb rax,rbx lifts");
    assert_eq!(equation.form, Form::Sub);
    assert!(
        equation.word.is_none(),
        "sbb rax,rbx computes a subtraction, not a borrow mask: {:?}",
        equation.word
    );
}

// T11.20.1, kernel-checked path: a witness minted from a real `CheckedVerdict`
// binds the verdict's theorem identity and records kernel provenance.  A
// witness naming a different obligation is refused.
#[test]
fn a_kernel_checked_witness_binds_the_verdict() {
    let witness = kernel_witness();
    assert!(witness.is_kernel_checked());
    assert!(matches!(witness.discharge(), Discharge::CheckedByKernel(_)));
    let theorem = witness
        .theorem()
        .expect("a kernel-checked witness carries a theorem identity");
    assert_eq!(theorem.theorem(), "PREAMBLE_ZERO_CONFIRMED");
    let expected =
        InitialisationObligation::new(ProgramPointId::preamble(), StateVersionId::initial())
            .proposition_digest();
    assert_eq!(theorem.conclusion_sha256(), expected.as_str());
    assert_eq!(witness.obligation().as_str(), "initialization/preamble");
}

// T11.20.3: two consecutive writes compose by substituting the first into the
// second.  `t` (the first destination) is the intermediate; the shared carry
// `c1` is *not* dropped.  Its `+B` contribution from the first equation and
// `-1` from the second combine in `Z[B]` to `(B-1)`, the new weighted term.
fn two_write_chain() -> (StepEquation, StepEquation) {
    let carry = |name: &str| CarryTerm {
        register: name.to_string(),
        encoding: CarryEncoding::BooleanFlag,
        origin: CarryOrigin::Synthetic,
    };
    let first = StepEquation {
        arch: Arch::Arm,
        form: Form::Add,
        result: "t".to_string(),
        left: "x".to_string(),
        right: "y".to_string(),
        carry_in: Some(carry("c0")),
        carry_out: Some(carry("c1")),
        word: None,
    };
    let second = StepEquation {
        arch: Arch::Arm,
        form: Form::Add,
        result: "z".to_string(),
        left: "t".to_string(),
        right: "w".to_string(),
        carry_in: Some(carry("c1")),
        carry_out: Some(carry("c2")),
        word: None,
    };
    (first, second)
}

#[test]
fn composing_two_writes_eliminates_the_intermediate_and_keeps_the_weighted_carry() {
    let (first, second) = two_write_chain();
    let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");
    let rendered = composed.render_with(Base::Symbol);
    assert_eq!(
        rendered, "z + B*c2 + (B-1)*c1 = x + y + w + c0",
        "the composed relation is the boxed form"
    );
    assert!(
        !rendered.contains('t'),
        "the intermediate value must be eliminated: {rendered}"
    );

    // Exact 64-bit check of the substitution, modulo the limb base.
    let base: u128 = 1u128 << 64;
    let x = base - 10;
    let y = base - 20;
    let c0 = 5u128;
    let t = (x + y + c0) % base;
    let c1 = (x + y + c0) / base;
    assert_eq!(c1, 1, "the synthetic case overflows the low word");
    let w = 100u128;
    let z = (t + w + c1) % base;
    let c2 = (t + w + c1) / base;
    let lhs = z + base * c2 + (base - 1) * c1;
    let rhs = x + y + w + c0;
    assert_eq!(lhs, rhs, "the composed identity holds exactly");
    assert!(c1 < base && c2 < base);
}

// T11.20.4: the certificate is data.  Replaying it over its own equations with
// its own multipliers reproduces the recorded identity.
#[test]
fn a_certificate_replays_to_the_same_identity() {
    let (first, second) = two_write_chain();
    let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");
    composed
        .certificate
        .check()
        .expect("the certificate replays over its equations");
    assert_eq!(
        composed.certificate.multipliers,
        vec![BasePoly::constant(1), BasePoly::constant(1)],
        "the eliminated value has coefficient +1/-1, so the multipliers are 1 and 1"
    );
    assert_eq!(
        composed.certificate.eliminated,
        vec![Quantity::value("t")],
        "the intermediate value is the only eliminated quantity"
    );
    assert_eq!(
        composed.render_with(Base::Symbol),
        "z + B*c2 + (B-1)*c1 = x + y + w + c0"
    );
}

// T11.20.4: a tampered certificate is refused.  Changing the result, a
// multiplier, an equation term, or the eliminated set all break the replay.
#[test]
fn a_tampered_certificate_is_refused() {
    let (first, second) = two_write_chain();
    let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");

    let mut changed_result = composed.certificate.clone();
    changed_result.result.terms[0].coefficient = BasePoly::constant(2);
    assert_eq!(
        changed_result.check(),
        Err(CertificateError::ResultMismatch),
        "a changed result coefficient must not replay"
    );

    let mut changed_multiplier = composed.certificate.clone();
    changed_multiplier.multipliers[0] = BasePoly::constant(2);
    assert_eq!(
        changed_multiplier.check(),
        Err(CertificateError::EliminatedNotCancelled {
            quantity: Quantity::value("t")
        }),
        "a changed multiplier no longer cancels the intermediate"
    );

    let mut changed_equation = composed.certificate.clone();
    changed_equation.equations[0]
        .terms
        .retain(|term| term.quantity != Quantity::carry_label("c1"));
    assert_eq!(
        changed_equation.check(),
        Err(CertificateError::ResultMismatch),
        "a changed equation must not replay"
    );

    let mut changed_elimination = composed.certificate.clone();
    changed_elimination.eliminated.push(Quantity::value("x"));
    assert_eq!(
        changed_elimination.check(),
        Err(CertificateError::EliminatedNotShared {
            quantity: Quantity::value("x")
        }),
        "an elimination that only touches one equation is refused"
    );
}

// T11.6.3: the channel count and weights are read from the composed system.
// The low word is the `B^0` channel, the high word the `B^1` channel.
#[test]
fn multi_channel_reads_the_weights_from_the_composed_system() {
    let residual = Quantity::value("R");
    let mut relation = LinearEquation::zero();
    relation.add_term(residual.clone(), BasePoly::constant(1));
    relation.add_term(Quantity::value("low"), BasePoly::constant(-1));
    relation.add_term(Quantity::value("high"), BasePoly::base_pow(1).neg());
    let invariant =
        MultiChannelInvariant::read_from(&relation, &residual).expect("two channels are read");
    assert_eq!(invariant.m(), 2, "low and high words are two channels");
    assert_eq!(
        invariant.weights(),
        vec![BasePoly::constant(1), BasePoly::base_pow(1)],
        "the weights are B^0 and B^1"
    );
    assert_eq!(invariant.render_with(Base::Symbol), "R = low + B*high");

    // The multi-channel form of the composed two-write relation is also read
    // from the system: the residual is the output `z`, and the carries are
    // channels of weights B and B-1.
    let (first, second) = two_write_chain();
    let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");
    let from_composed = MultiChannelInvariant::read_from(&composed.relation, &Quantity::value("z"))
        .expect("the composed relation reads as channels");
    assert_eq!(
        from_composed.m(),
        6,
        "every non-residual term is a channel: four operands and two carries"
    );
}

// T11.21.6: the decoded operands determine the low/high pairing.  `mul` gives
// the low word, `umulh` the high word, and both read the same two SSA values.
// The product is one typed atom with two channels, not an expanded polynomial.
fn arm_product_body() -> Vec<Step> {
    vec![
        step("mul", &["x13", "x11", "x12"]),
        step("umulh", &["x11", "x11", "x12"]),
        step("adcs", &["x6", "x6", "x13"]),
        step("adcs", &["x7", "x7", "x11"]),
    ]
}

#[test]
fn a_mul_umulh_pair_yields_low_and_high_channels() {
    let body = arm_product_body();
    let pairs: Vec<ProductChannels> =
        widening_products(Arch::Arm, &body).expect("the mul/umulh pair is established");
    assert_eq!(pairs.len(), 1, "one product pair");
    assert_eq!(
        pairs[0].product,
        ProductTerm::new("x11@0", "x12@0"),
        "both instructions read the same versioned operands"
    );
    assert_eq!(pairs[0].low, "x13@1", "mul writes the low word");
    assert_eq!(pairs[0].high, "x11@1", "umulh writes the high word");

    let invariant = pairs[0].invariant();
    assert_eq!(invariant.m(), 2, "the low and high words are two channels");
    assert_eq!(
        invariant.weights(),
        vec![BasePoly::constant(1), BasePoly::base_pow(1)],
        "the channels carry weights B^0 and B^1"
    );
    assert_eq!(
        invariant.render_with(Base::Symbol),
        "x11@0*x12@0 = x13@1 + B*x11@1"
    );
}

// T11.21.6: the composition treats `x*y` as one atom.  It is linear in the
// product and in the two channels; it does not introduce `x11@0` or `x12@0` as
// separate terms (which would be the operand cross-terms).
#[test]
fn the_product_is_linear_in_its_decomposition() {
    let body = arm_product_body();
    let BodyComposition::Composed(composed) = compose_body(Arch::Arm, &body) else {
        panic!("the product body must compose");
    };
    let product = Quantity::Product(ProductTerm::new("x11@0", "x12@0"));
    assert_eq!(
        composed.relation.coefficient(&product),
        Some(&BasePoly::constant(-1)),
        "the product is exactly one atom"
    );
    assert!(
        composed
            .relation
            .coefficient(&Quantity::value("x11@0"))
            .is_none(),
        "the operand is not expanded into the relation"
    );
    assert!(
        composed
            .relation
            .coefficient(&Quantity::value("x12@0"))
            .is_none(),
        "the operand is not expanded into the relation"
    );
    assert_eq!(
        composed.relation.coefficient(&Quantity::value("x6@1")),
        Some(&BasePoly::constant(1))
    );
    assert_eq!(
        composed.relation.coefficient(&Quantity::value("x7@1")),
        Some(&BasePoly::base_pow(1))
    );
    assert_eq!(
        composed.relation.coefficient(&Quantity::value("x7@0")),
        Some(&BasePoly::base_pow(1).neg())
    );
    assert_eq!(
        composed.relation.coefficient(&Quantity::value("x6@0")),
        Some(&BasePoly::constant(-1))
    );
    assert_eq!(
        composed.relation.coefficient(&Quantity::carry_label("c2")),
        Some(&BasePoly::base_pow(2))
    );
    assert_eq!(
        composed.relation.coefficient(&Quantity::carry_label("c0")),
        Some(&BasePoly::constant(-1))
    );
    let rendered = composed.render_with(Base::Symbol);
    assert!(
        rendered.contains("x11@0*x12@0"),
        "the rendered relation carries the product atom: {rendered}"
    );
}

// T11.21.6: a widening write with no partner is refused, in both directions.
#[test]
fn an_unpaired_widening_multiply_is_refused() {
    let low_only = vec![step("mul", &["x13", "x11", "x12"])];
    match widening_products(Arch::Arm, &low_only) {
        Err(CompositionRefusal::WideningProductUnpaired { mnemonic, slot, .. }) => {
            assert_eq!(mnemonic, "mul");
            assert_eq!(slot, "low");
        }
        other => panic!("a low word alone must be refused, got {other:?}"),
    }

    let high_only = vec![step("umulh", &["x11", "x11", "x12"])];
    match widening_products(Arch::Arm, &high_only) {
        Err(CompositionRefusal::WideningProductUnpaired { mnemonic, slot, .. }) => {
            assert_eq!(mnemonic, "umulh");
            assert_eq!(slot, "high");
        }
        other => panic!("a high word alone must be refused, got {other:?}"),
    }

    // Same mnemonics but different decoded operands do not pair.
    let mismatched = vec![
        step("mul", &["x13", "x11", "x12"]),
        step("umulh", &["x14", "x11", "x13"]),
    ];
    assert!(matches!(
        widening_products(Arch::Arm, &mismatched),
        Err(CompositionRefusal::WideningProductUnpaired { .. })
    ));
}

// T11.22.3: an unmodelled write between the two halves of a widening pair is
// not invisible.  `mov x11,x15` overwrites a product operand, so the two halves
// no longer read one value and the pair is refused rather than composed.
#[test]
fn a_move_between_a_mul_and_an_umulh_invalidates_the_pairing() {
    let body = vec![
        step("mul", &["x13", "x11", "x12"]),
        step("mov", &["x11", "x15"]),
        step("umulh", &["x14", "x11", "x12"]),
    ];
    match widening_products(Arch::Arm, &body) {
        Err(CompositionRefusal::WideningProductInvalidated { register, .. }) => {
            assert_eq!(register, "x11", "the overwritten operand is named");
        }
        other => panic!("a move between the halves must invalidate the pair, got {other:?}"),
    }
    assert!(matches!(
        compose_body(Arch::Arm, &body),
        BodyComposition::Missing(CompositionRefusal::WideningProductInvalidated { .. })
    ));
}

// T11.22.3: a load writes its destination.  A load of a product operand between
// the two halves changes the later half's value, so the pair is refused.
#[test]
fn a_load_between_a_pair_invalidates_the_pairing() {
    let body = vec![
        step("mul", &["x13", "x11", "x12"]),
        step("ldr", &["x11", "[x0]"]),
        step("umulh", &["x14", "x11", "x12"]),
    ];
    match widening_products(Arch::Arm, &body) {
        Err(CompositionRefusal::WideningProductInvalidated { register, .. }) => {
            assert_eq!(register, "x11");
        }
        other => panic!("a load between the halves must invalidate the pair, got {other:?}"),
    }
}

// T11.22.3: an unmodelled write that does not touch a product operand does not
// invalidate the pair.
#[test]
fn a_move_that_does_not_touch_the_operands_does_not_invalidate() {
    let body = vec![
        step("mul", &["x13", "x11", "x12"]),
        step("mov", &["x15", "x16"]),
        step("umulh", &["x11", "x11", "x12"]),
    ];
    let pairs = widening_products(Arch::Arm, &body).expect("the pair is still established");
    assert_eq!(pairs.len(), 1);
    assert_eq!(
        pairs[0].product,
        ProductTerm::new("x11@0", "x12@0"),
        "both halves still read the same values"
    );
}

// T11.22.3: consolidating the lifters must not change the composition of the
// plain two-`adcs` body.
#[test]
fn the_consolidated_lifter_still_composes_the_two_adcs_body() {
    let body = decoded_two_adcs();
    let equations =
        lift_body(Arch::Arm, &body).expect("the projected carry lift accepts the chain");
    assert_eq!(equations.len(), 2, "one carry equation per adcs");
    assert_eq!(equations[0].result, "x4@1");
    assert_eq!(equations[1].result, "x4@2");
    match compose_body(Arch::Arm, &body) {
        BodyComposition::Composed(composed) => assert_eq!(
            composed.render_with(Base::Symbol),
            "x4@2 + B*c2 + (B-1)*c1 = x4@0 + x8@0 + x9@0 + c0",
            "the complete lifter gives the same composition as before"
        ),
        BodyComposition::Missing(refusal) => panic!("expected Composed, got {refusal}"),
    }
}

// T11.22.3: the complete lifter gives every instruction an effect, and an
// unmodelled write to a live product operand carries an invalidation.
#[test]
fn every_instruction_contributes_a_typed_state_effect() {
    let body = vec![
        step("ldr", &["x11", "[x14]"]),
        step("mul", &["x13", "x11", "x12"]),
        step("umulh", &["x11", "x11", "x12"]),
        step("mov", &["x11", "x15"]),
        step("str", &["x13", "[x0]"]),
        step("b.ne", &["0x0"]),
    ];
    let effects = state_effects(Arch::Arm, &body).expect("every instruction is accounted for");
    assert_eq!(effects.len(), body.len(), "one effect per instruction");
    assert!(matches!(effects[0].kind, StateEffectKind::Load { .. }));
    assert!(matches!(effects[1].kind, StateEffectKind::Widening { .. }));
    assert!(matches!(effects[2].kind, StateEffectKind::Widening { .. }));
    assert!(matches!(effects[3].kind, StateEffectKind::Move { .. }));
    assert!(
        effects[3].invalidation.is_some(),
        "the move overwrites x11, which the product read"
    );
    assert!(matches!(effects[4].kind, StateEffectKind::Store));
    assert!(matches!(effects[5].kind, StateEffectKind::Control));
}

// T11.22.2: `umulh` and `smulh` are not the same high-word operation.  The low
// word of `mul` is shared, but the pair's semantics is fixed by the high word and
// the product atom carries it, so an unsigned and a signed high word never unify.
#[test]
fn umulh_and_smulh_are_not_the_same_semantics() {
    let unsigned = vec![
        step("mul", &["x13", "x11", "x12"]),
        step("umulh", &["x11", "x11", "x12"]),
    ];
    let signed = vec![
        step("mul", &["x13", "x11", "x12"]),
        step("smulh", &["x11", "x11", "x12"]),
    ];
    let unsigned_pairs = widening_products(Arch::Arm, &unsigned).expect("mul/umulh pair");
    let signed_pairs = widening_products(Arch::Arm, &signed).expect("mul/smulh pair");
    assert_eq!(
        unsigned_pairs[0].semantics(),
        ProductSemantics::Unsigned { width: 64 },
        "umulh is the unsigned high word"
    );
    assert_eq!(
        signed_pairs[0].semantics(),
        ProductSemantics::Signed { width: 64 },
        "smulh is the signed high word"
    );
    assert_ne!(
        unsigned_pairs[0].product, signed_pairs[0].product,
        "the signed and unsigned products are distinct quantities over the same operands"
    );

    // x86: one-operand `mul` is unsigned, one-operand `imul` is signed.
    let x86_unsigned =
        widening_products(Arch::X86, &[step("mul", &["rbx"])]).expect("x86 mul writes rdx:rax");
    let x86_signed =
        widening_products(Arch::X86, &[step("imul", &["rbx"])]).expect("x86 imul writes rdx:rax");
    assert_eq!(
        x86_unsigned[0].semantics(),
        ProductSemantics::Unsigned { width: 64 }
    );
    assert_eq!(
        x86_signed[0].semantics(),
        ProductSemantics::Signed { width: 64 }
    );
    assert_ne!(x86_unsigned[0].product, x86_signed[0].product);
}

// T11.22.2: for the 64-bit bit pattern of `-1 * 1` the high word depends on the
// signedness: unsigned `(2^64-1)*1` has high word 0, signed `(-1)*1` has high
// word 0xffff_ffff_ffff_ffff.  The two must not be treated as one quantity.
#[test]
fn the_signed_high_word_of_minus_one_times_one_differs_from_unsigned() {
    let minus_one_bits: u64 = (-1i64) as u64;
    let one_bits: u64 = 1;

    let unsigned_product = (minus_one_bits as u128) * (one_bits as u128);
    let signed_product = (minus_one_bits as i64 as i128) * (one_bits as i64 as i128);

    let unsigned_high = (unsigned_product >> 64) as u64;
    let signed_high = ((signed_product as u128) >> 64) as u64;
    assert_eq!(unsigned_high, 0, "the unsigned high word is 0");
    assert_eq!(
        signed_high,
        u64::MAX,
        "the signed high word is the all-ones sign extension"
    );
    assert_ne!(unsigned_high, signed_high, "the high words differ");
    assert_eq!(unsigned_high as u128, unsigned_product >> 64);
    assert_eq!(signed_high as u128, (signed_product as u128) >> 64);

    // The typed semantics keep them apart even though the operand bits are
    // identical.
    assert_ne!(
        ProductSemantics::Unsigned { width: 64 },
        ProductSemantics::Signed { width: 64 }
    );
}

// T11.22.2: the decomposition certificate records the signedness of the pair it
// certifies; the product atom in the recorded equation is the signed atom.
#[test]
fn the_product_certificate_records_its_semantics() {
    let body = vec![
        step("mul", &["x13", "x11", "x12"]),
        step("smulh", &["x11", "x11", "x12"]),
    ];
    let pairs = widening_products(Arch::Arm, &body).expect("mul/smulh pair");
    let pair = &pairs[0];
    assert_eq!(
        pair.semantics(),
        ProductSemantics::Signed { width: 64 },
        "the pair records the signed high word"
    );
    assert_eq!(pair.product.semantics, pair.semantics());

    let decomposition = pair.decomposition();
    let recorded = decomposition
        .terms()
        .iter()
        .find_map(|(monomial, _)| match monomial.as_quantity() {
            Some(Quantity::Product(product)) => Some(product),
            _ => None,
        })
        .expect("the decomposition records the product atom");
    assert_eq!(
        recorded.semantics,
        ProductSemantics::Signed { width: 64 },
        "the certificate's product atom carries the signedness"
    );
    assert_eq!(recorded.left, "x11@0");
    assert_eq!(recorded.right, "x12@0");
}

// T11.24.3: the two interpretations do not share a decomposition.  For
// -1 * 1 the 128-bit two's-complement pattern is all ones: low = high = B-1.
// The unsigned reading reconstructs B^2-1; the signed reading subtracts
// B^2*sigma (sigma = 1) and reproduces -1.
#[test]
fn the_signed_decomposition_reproduces_minus_one() {
    let width = 64u32;
    let base: u128 = 1u128 << width;
    // The exact signed product -1 and its 128-bit two's-complement words.
    let signed_product: i128 = -1;
    let pattern = signed_product as u128;
    let low = pattern & (base - 1);
    let high = pattern >> width;
    assert_eq!(low, base - 1, "the low word is B-1");
    assert_eq!(high, base - 1, "the unsigned high word is B-1");
    let naive = low + high * base;
    assert_eq!(naive, u128::MAX, "the naive reconstruction is B^2-1");

    let signed_pair = ProductChannels {
        product: ProductTerm::with_semantics("a@0", "b@0", ProductSemantics::signed(width)),
        low: "lo@1".to_string(),
        high: "hi@1".to_string(),
        semantics: ProductSemantics::signed(width),
    };
    let unsigned_pair = ProductChannels {
        product: ProductTerm::with_semantics("a@0", "b@0", ProductSemantics::unsigned(width)),
        low: "lo@1".to_string(),
        high: "hi@1".to_string(),
        semantics: ProductSemantics::unsigned(width),
    };

    // The symbolic decomposition differs: only the signed one carries
    // `-B^2*sigma`.
    let sign_quantity = Quantity::ProductSign(SignedProductSign::new("hi@1", width));
    assert_eq!(
        signed_pair.decomposition().coefficient(&sign_quantity),
        Some(&BasePoly::base_pow(2).neg()),
        "the signed decomposition carries the -B^2*sigma correction"
    );
    assert!(
        unsigned_pair
            .decomposition()
            .coefficient(&sign_quantity)
            .is_none(),
        "the unsigned decomposition carries no correction"
    );

    // Replaying the decompositions at the concrete words.
    assert_eq!(
        signed_pair.reconstruct(low, high),
        ProductReconstruction::Signed(-1),
        "the signed decomposition reproduces -1"
    );
    assert_eq!(
        unsigned_pair.reconstruct(low, high),
        ProductReconstruction::Unsigned(u128::MAX),
        "the unsigned decomposition reconstructs B^2-1"
    );
    assert_ne!(
        unsigned_pair.reconstruct(low, high),
        ProductReconstruction::Signed(-1),
        "the unsigned reading does not reproduce -1"
    );

    // The signed decomposition's composition certificate replays.
    let body = vec![
        step("mul", &["x13", "x11", "x12"]),
        step("smulh", &["x11", "x11", "x12"]),
        step("adcs", &["x6", "x6", "x13"]),
        step("adcs", &["x7", "x7", "x11"]),
    ];
    let BodyComposition::Composed(composed) = compose_body(Arch::Arm, &body) else {
        panic!("the signed product body must compose");
    };
    assert_eq!(
        composed.certificate.equations.len(),
        3,
        "the signed decomposition plus the two carry equations"
    );
    composed
        .certificate
        .check()
        .expect("the signed decomposition certificate replays");
}

// T11.21.6: the decomposition certificate is data and replays from its own
// equations; the composed relation is the boxed 128-bit accumulate form.
#[test]
fn the_product_certificate_replays() {
    let body = arm_product_body();
    let BodyComposition::Composed(composed) = compose_body(Arch::Arm, &body) else {
        panic!("the product body must compose");
    };
    composed
        .certificate
        .check()
        .expect("the product certificate replays over its own equations");
    assert!(
        !composed.certificate.eliminated.is_empty(),
        "the composition eliminates at least one product channel"
    );
    assert_eq!(
        composed.render_with(Base::Symbol),
        "B*x7@1 + x6@1 + B^2*c2 = x11@0*x12@0 + x6@0 + B*x7@0 + c0",
        "the composed relation is the boxed 128-bit accumulate form"
    );
}

// A real straight-line slice, decoded through the project's own disassembler
// parser rather than a hand-built `Step` array.  The text is `objdump -d
// --no-show-raw-insn` output for `adcs x4, x4, x8; adcs x4, x4, x9`.
fn decoded_two_adcs() -> Vec<Step> {
    let text = "\
0000000000000000 <slice>:\n\
   0:\tadcs\tx4, x4, x8\n\
   4:\tadcs\tx4, x4, x9\n";
    let steps = parse_disassembly(text);
    assert_eq!(steps.len(), 2, "the fixture decodes to two instructions");
    assert_eq!(steps[0].mnemonic, "adcs");
    assert_eq!(steps[1].mnemonic, "adcs");
    steps
}

// T11.21.2: two writes to one register are two distinct SSA versions.  The
// second `adcs x4, ...` reads the version written by the first, and the
// intermediate version is eliminated by the composition rather than conflated
// by register name.
#[test]
fn two_writes_to_one_register_get_distinct_versions() {
    let body = decoded_two_adcs();
    let equations = lift_body(Arch::Arm, &body).expect("the versioned lift accepts the chain");
    assert_eq!(equations.len(), 2, "one equation per carry-threading write");

    assert_eq!(equations[0].result, "x4@1");
    assert_eq!(
        equations[0].left, "x4@0",
        "the first write reads the entry x4"
    );
    assert_eq!(equations[0].right, "x8@0");
    assert_eq!(equations[1].result, "x4@2");
    assert_eq!(
        equations[1].left, "x4@1",
        "the second write reads the first write's version, not x4@0"
    );
    assert_eq!(equations[1].right, "x9@0");
    assert_ne!(equations[0].result, equations[1].result);

    // Two carry writes are two carry versions, threaded through the chain.
    assert_eq!(
        equations[0]
            .carry_in
            .as_ref()
            .expect("the recurrence reads a carry")
            .register,
        "c0"
    );
    assert_eq!(
        equations[0]
            .carry_out
            .as_ref()
            .expect("the recurrence writes a carry")
            .register,
        "c1"
    );
    assert_eq!(
        equations[1]
            .carry_in
            .as_ref()
            .expect("the recurrence reads a carry")
            .register,
        "c1"
    );
    assert_eq!(
        equations[1]
            .carry_out
            .as_ref()
            .expect("the recurrence writes a carry")
            .register,
        "c2"
    );

    let BodyComposition::Composed(composed) = compose_body(Arch::Arm, &body) else {
        panic!("a versioned chain must compose");
    };
    assert!(
        composed
            .relation
            .coefficient(&Quantity::value("x4@1"))
            .is_none(),
        "the intermediate version is eliminated, not left in the relation"
    );
}

// T11.58.5.4: a flag-only arithmetic form (`cmp`/`cmn`) has a form but no
// destination.  It is lifted as a flag write, not refused as `UnsupportedShape`,
// and a following non-carry `adds` whose carry is threaded into an `adc` is
// lifted as a digit add.  The whole outer carry/source body therefore composes.
#[test]
fn a_flag_only_compare_lifts_and_the_outer_carry_chain_composes() {
    let body = vec![
        step("adcs", &["x10", "x10", "x14"]),
        step("adc", &["x14", "xzr", "xzr"]),
        step("cmp", &["x8", "x2"]),
        step("adds", &["x10", "x10", "x13"]),
        step("adc", &["x14", "x14", "xzr"]),
    ];
    let effects = state_effects(Arch::Arm, &body).expect("the outer body lifts");
    assert_eq!(effects.len(), body.len(), "one effect per instruction");
    assert!(
        matches!(effects[2].kind, StateEffectKind::FlagWrite),
        "the `cmp` is a flag write, not an arithmetic equation: {:?}",
        effects[2].kind
    );
    assert!(
        matches!(
            effects[3].kind,
            StateEffectKind::Arithmetic { equation: Some(_) }
        ),
        "the carry-threading `adds` is a digit add: {:?}",
        effects[3].kind
    );
    let composed = compose_body_general(Arch::Arm, &body)
        .expect("the outer carry/source body composes through the DAG elimination");
    assert!(
        composed
            .relation
            .coefficient(&Quantity::value("x10@1"))
            .is_none()
            && composed
                .relation
                .coefficient(&Quantity::value("x14@1"))
                .is_none(),
        "the intermediate versions are eliminated: {}",
        composed.relation.render_with(Base::Symbol, &[])
    );
    assert!(
        composed
            .relation
            .coefficient(&Quantity::value("x10@2"))
            .is_some()
            && composed
                .relation
                .coefficient(&Quantity::value("x14@2"))
                .is_some(),
        "the exit accumulator and carry survive: {}",
        composed.relation.render_with(Base::Symbol, &[])
    );
}

// A loop test does not become a digit add.  `adds` with no carry reader and no
// product is loop-control arithmetic, and a `cmp` is a flag write; neither
// contributes a carry equation.  The liveness rule (not the mnemonic) decides.
#[test]
fn a_loop_test_does_not_become_a_digit_add() {
    let body = vec![
        step("adds", &["x6", "x6", "x8"]),
        step("cmp", &["x6", "x0"]),
    ];
    let effects = state_effects(Arch::Arm, &body).expect("the loop test lifts");
    assert!(
        matches!(
            effects[0].kind,
            StateEffectKind::Arithmetic { equation: None }
        ),
        "the loop-control `adds` is not a digit add: {:?}",
        effects[0].kind
    );
    assert!(
        matches!(effects[1].kind, StateEffectKind::FlagWrite),
        "the `cmp` is a flag write: {:?}",
        effects[1].kind
    );
}

// A carry that is genuinely live across a flag write is still a refusal.  Here
// the `adcs` produces `c1`, the `cmp` clobbers the flag, and the `adc` reads `c1`
// on the far side: the two runs cannot be joined.
#[test]
fn a_carry_clobbered_while_live_still_invalidates() {
    let body = vec![
        step("adcs", &["x4", "x4", "x8"]),
        step("cmp", &["x0", "x1"]),
        step("adc", &["x4", "x4", "x9"]),
    ];
    match compose_body_general(Arch::Arm, &body) {
        Err(CompositionRefusal::FlagInvalidated { instruction }) => assert_eq!(instruction, 1),
        Ok(composed) => panic!(
            "a live carry across a flag write must be refused, not joined: {}",
            composed.relation.render_with(Base::Symbol, &[])
        ),
        Err(other) => panic!("expected FlagInvalidated, got {other}"),
    }
}

// T11.21.3: decoded steps -> versioned equations -> elimination returns a real
// `Composed`, not `Missing(UnsupportedShape)`.
#[test]
fn compose_body_returns_composed_for_two_consecutive_adcs() {
    let body = decoded_two_adcs();
    match compose_body(Arch::Arm, &body) {
        BodyComposition::Composed(composed) => {
            assert_eq!(
                composed.render_with(Base::Symbol),
                "x4@2 + B*c2 + (B-1)*c1 = x4@0 + x8@0 + x9@0 + c0",
                "the composed relation is the boxed two-write form over SSA versions"
            );
        }
        BodyComposition::Missing(refusal) => panic!("expected Composed, got {refusal}"),
    }
}

// T11.21.3: the intermediate register version is eliminated and the shared
// carry is folded into the exact `(B-1)` weight by the composition.  The carry
// version is not dropped: it survives only with that composite coefficient,
// exactly as in the synthetic `c0/c1/c2` example.
#[test]
fn the_composed_body_relation_eliminates_the_intermediate_register() {
    let body = decoded_two_adcs();
    let BodyComposition::Composed(composed) = compose_body(Arch::Arm, &body) else {
        panic!("a versioned chain must compose");
    };
    assert!(
        composed
            .relation
            .coefficient(&Quantity::value("x4@1"))
            .is_none(),
        "x4@1 must be eliminated"
    );
    let coefficient = composed
        .relation
        .coefficient(&Quantity::carry_label("c1"))
        .expect("the shared carry survives with a weighted coefficient");
    assert_eq!(
        coefficient
            .coeffs()
            .expect("the shared carry's coefficient is Z[B]"),
        [ExactInt::from_i64(-1), ExactInt::from_i64(1)],
        "the shared carry's coefficient is the polynomial B-1"
    );
}

// T11.77.18: the x86 carry-save multiply-accumulate materialises the borrow in
// `sbb rbx,rbx` and folds it back with `sub rdx,rbx`.  The two carry-reading
// steps have different forms, but only the `adc` is a digit sum: `sbb r,r`
// encodes the carry as the `-c` mask, exactly as `lift_step` records via
// `mask_materialisation`.  The versioned lift must not call that a conflicting
// form, and the consuming `sub` must fold the encoded carry in rather than read
// an unconstrained mask word, so the principal body composes.
#[test]
fn the_x86_carry_materialisation_does_not_conflict_and_the_body_composes() {
    let body = vec![
        step("adc", &["r11", "[rsi+r10*8]"]),
        step("sbb", &["rbx", "rbx"]),
        step("mov", &["rax", "[r8+r10*8]"]),
        step("mul", &["r9"]),
        step("sub", &["rdx", "rbx"]),
        step("add", &["rax", "r11"]),
        step("mov", &["[rsi+r10*8]", "rax"]),
        step("mov", &["r11", "rdx"]),
        step("inc", &["r10"]),
        step("dec", &["rcx"]),
    ];
    let lifted = lift_body(Arch::X86, &body)
        .expect("the carry materialisation is not a conflicting add/sub form");
    assert!(
        lifted.iter().any(|equation| equation.carry_in.is_some()),
        "the carry chain is lifted, not dropped"
    );
    let BodyComposition::Composed(composed) = compose_body(Arch::X86, &body) else {
        panic!("the materialisation-corrected body must compose");
    };
    assert!(
        composed
            .relation
            .coefficient(&Quantity::value("rbx@1"))
            .is_none(),
        "the mask word is folded into the carry, not left free: {}",
        composed.render_with(Base::Symbol)
    );
    assert!(
        composed.render_with(Base::Symbol).contains("rax@0*r9@0"),
        "the product channel survives without expansion: {}",
        composed.render_with(Base::Symbol)
    );
    composed
        .certificate
        .check()
        .expect("the composed certificate replays over its own equations");
}

// T11.88.8: the carry reconstructed by `sbb r,r` is a materialised quantity, not
// the live machine flag.  The body's `sub d,r` folds the mask carry in, and that
// carry must be typed `MaterialisedMask` (and `is_materialised()`), while a plain
// `adc` carry read is a `MachineFlag`.
#[test]
fn a_materialised_carry_is_typed_distinctly_from_the_machine_flag() {
    let body = vec![
        step("adc", &["r11", "r10"]),
        step("sbb", &["rbx", "rbx"]),
        step("sub", &["rdx", "rbx"]),
    ];
    let equations = lift_body(Arch::X86, &body).expect("the materialisation body lifts");
    let materialised = equations
        .iter()
        .filter_map(|equation| equation.carry_in.as_ref())
        .find(|carry| carry.is_materialised())
        .expect("`sub rdx,rbx` folds the `sbb rbx,rbx` mask carry in");
    assert!(
        matches!(materialised.origin, CarryOrigin::MaterialisedMask { .. }),
        "the reconstructed carry is materialised, not the live flag: {:?}",
        materialised.origin
    );
    assert!(
        !matches!(materialised.origin, CarryOrigin::MachineFlag { .. }),
        "a materialised carry must not claim the machine flag"
    );

    let plain = lift_step(Arch::X86, &[step("adc", &["r11", "r10"])]).expect("adc lifts");
    let carry = plain.carry_in.as_ref().expect("adc reads a carry");
    assert!(
        matches!(carry.origin, CarryOrigin::MachineFlag { .. }),
        "a direct flag carry is the machine flag: {:?}",
        carry.origin
    );
    assert!(
        !carry.is_materialised(),
        "a plain adc carry is not materialised"
    );
}

// T11.77.21: the second `bignum_cmadd` phase is the carry-propagation tail
// `adc qword ptr [z + 8*i], r11`.  Its destination is a stored limb: the same
// typed address (`base + index*stride`) names the old value and the new value,
// distinguished by SSA phase, so the memory read-modify-write is a recurrence
// over the same typed carry quantities the register path uses.  The relation is
// `z' + B*c_out = z + r + c_in`.
#[test]
fn a_stored_limb_carry_propagation_composes_to_its_recurrence() {
    let body = vec![
        step("adc", &["qword ptr [rsi+r10*8]", "r11"]),
        step("inc", &["r10"]),
        step("dec", &["rdi"]),
    ];
    let BodyComposition::Composed(composed) = compose_body(Arch::X86, &body) else {
        panic!("a stored-limb carry propagation must compose");
    };
    composed
        .certificate
        .check()
        .expect("the single stored-limb equation replays from its own certificate");
    assert_eq!(
        composed.render_with(Base::Symbol),
        "mem[rsi@0+r10@0*8]@1 + B*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0"
    );
}

// T11.77.21: the stored-limb channel is keyed by a typed general
// `base + index*stride` address.  A base-only access is refused by name rather
// than coerced into a channel.
#[test]
fn a_stored_limb_channel_refuses_a_non_general_address() {
    let body = vec![step("adc", &["qword ptr [rsi]", "r11"])];
    assert_eq!(
        lift_body(Arch::X86, &body),
        Err(LiftRefusal::StoredLimbAddress {
            operand: "qword ptr [rsi]".to_string(),
        })
    );
}

// T11.77.21: the stored limb must be exactly one 64-bit word; a 32-bit access
// (`dword ptr`) or a non-8-byte stride is a width mismatch, not a channel.
#[test]
fn a_stored_limb_channel_refuses_a_mismatched_width() {
    for operand in ["dword ptr [rsi+r10*8]", "qword ptr [rsi+r10*4]"] {
        let body = vec![step("adc", &[operand, "r11"])];
        assert_eq!(
            lift_body(Arch::X86, &body),
            Err(LiftRefusal::StoredLimbWidth {
                operand: operand.to_string(),
            })
        );
    }
}

// T11.77.21: the value operand must be provably disjoint from the address.  A
// value register that is also the base or index is refused by name.
#[test]
fn a_stored_limb_channel_refuses_an_aliasing_value() {
    let body = vec![step("adc", &["qword ptr [rsi+r10*8]", "rsi"])];
    assert_eq!(
        lift_body(Arch::X86, &body),
        Err(LiftRefusal::StoredLimbAlias {
            operand: "qword ptr [rsi+r10*8]".to_string(),
        })
    );
}

// T11.21.3: the certificate is data produced from the real body; replaying it
// over its own equations reproduces the recorded identity.
#[test]
fn the_body_certificate_replays() {
    let body = decoded_two_adcs();
    let BodyComposition::Composed(composed) = compose_body(Arch::Arm, &body) else {
        panic!("a versioned chain must compose");
    };
    composed
        .certificate
        .check()
        .expect("the body certificate replays over its own equations");
    assert_eq!(
        composed.certificate.eliminated,
        vec![Quantity::value("x4@1")],
        "the intermediate register version is the eliminated quantity"
    );
    assert_eq!(
        composed.render_with(Base::Symbol),
        "x4@2 + B*c2 + (B-1)*c1 = x4@0 + x8@0 + x9@0 + c0"
    );
}

#[test]
fn the_certificate_checks_its_side_conditions() {
    let (first, second) = two_write_chain();
    let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");

    let mut wrong_base = composed.certificate.clone();
    for condition in &mut wrong_base.side_conditions {
        if let SideCondition::LimbBase { base_bits } = condition {
            *base_bits = 32;
        }
    }
    assert!(matches!(
        wrong_base.check(),
        Err(CertificateError::SideCondition { .. })
    ));

    let mut claimed_zero = composed.certificate.clone();
    for condition in &mut claimed_zero.side_conditions {
        if let SideCondition::InitialCarry { established, .. } = condition {
            *established = true;
        }
    }
    assert!(matches!(
        claimed_zero.check(),
        Err(CertificateError::SideCondition { .. })
    ));
}

// T11.22.4: a three-equation chain's certificate must name the original
// per-instruction equations, not return only the last pair with the accumulated
// relation as an opaque premise.  `R = Σ_j λ_j E_j` replays from the originals.
fn decoded_three_adcs() -> Vec<Step> {
    let text = "\
0000000000000000 <slice>:\n\
   0:\tadcs\tx4, x4, x8\n\
   4:\tadcs\tx4, x4, x9\n\
   8:\tadcs\tx4, x4, x10\n";
    let steps = parse_disassembly(text);
    assert_eq!(steps.len(), 3, "the fixture decodes to three instructions");
    steps
}

#[test]
fn a_three_equation_chain_checks_against_the_original_equations() {
    let body = decoded_three_adcs();
    let originals = lift_body(Arch::Arm, &body).expect("the versioned lift accepts the chain");
    assert_eq!(originals.len(), 3, "one equation per carry-threading write");

    let BodyComposition::Composed(composed) = compose_body(Arch::Arm, &body) else {
        panic!("a three-write chain must compose");
    };
    assert_eq!(
        composed.certificate.equations.len(),
        3,
        "the certificate keeps all three original equations"
    );
    assert_eq!(composed.certificate.multipliers.len(), 3);

    // Every recorded equation is the original per-instruction linear equation,
    // in program order; none is the accumulated relation.
    for (recorded, original) in composed.certificate.equations.iter().zip(&originals) {
        let expected = original.linear_over_labels();
        let actual: Vec<(Quantity, BasePoly)> = recorded
            .terms
            .iter()
            .map(|term| (term.quantity.clone(), term.coefficient.clone()))
            .collect();
        let expected: Vec<(Quantity, BasePoly)> = expected
            .quantity_terms()
            .map(|(quantity, coefficient)| (quantity.clone(), coefficient.clone()))
            .collect();
        assert_eq!(
            actual, expected,
            "the certificate names the original equation, not an intermediate accumulated relation"
        );
    }

    composed
        .certificate
        .check()
        .expect("the ancestry certificate replays from the original equations");
    assert!(
        composed
            .relation
            .coefficient(&Quantity::value("x4@1"))
            .is_none(),
        "the first intermediate is eliminated"
    );
    assert!(
        composed
            .relation
            .coefficient(&Quantity::value("x4@2"))
            .is_none(),
        "the second intermediate is eliminated"
    );
}

#[test]
fn a_tampered_intermediate_premise_is_refused() {
    let body = decoded_three_adcs();
    let BodyComposition::Composed(composed) = compose_body(Arch::Arm, &body) else {
        panic!("a three-write chain must compose");
    };

    let mut tampered = composed.certificate.clone();
    let term = tampered.equations[1]
        .terms
        .first_mut()
        .expect("the intermediate equation is non-empty");
    term.coefficient = term.coefficient.add(&BasePoly::constant(1));
    assert!(
        tampered.check().is_err(),
        "a tampered original equation must not replay"
    );
}

// ---------------------------------------------------------------------------
// T11.21.7 -- symbolic summation over a decoded loop bound
// ---------------------------------------------------------------------------

/// A decoded step with an explicit programme counter, so the CFG's branch
/// targets resolve.
fn addressed(rows: &[(i64, &str, &str)]) -> Vec<Step> {
    rows.iter()
        .enumerate()
        .map(|(index, (address, mnemonic, operands))| Step {
            index: index + 1,
            mnemonic: (*mnemonic).to_string(),
            operands: operands.split_whitespace().map(|o| o.to_string()).collect(),
            raw: String::new(),
            address: *address,
        })
        .collect()
}

/// A decoded inner accumulate loop: load `b[j]`, multiply by the fixed `a[i]`,
/// accumulate into the three-word window `x6/x7/x8`, step the counter `X13` down.
fn decoded_inner_loop() -> Vec<Step> {
    addressed(&[
        (0x0, "ldr", "x12 [x3,x13,lsl#3]"),
        (0x4, "mul", "x14 x11 x12"),
        (0x8, "adds", "x6 x6 x14"),
        (0xc, "adcs", "x7 x7 xzr"),
        (0x10, "adc", "x8 x8 xzr"),
        (0x14, "sub", "x13 x13 #1"),
        (0x18, "cbnz", "x13 0x0"),
        (0x1c, "ret", ""),
    ])
}

/// The per-iteration relation `compose_body` derives for the madd inner body:
/// `B^2*x8@1 + x6@1 + B*x7@1 - (a_i*b_j) - x6@0 - B*x7@0 - B^2*x8@0 = 0`.
fn madd_inner_recurrence() -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_term(Quantity::value("x8@1"), BasePoly::base_pow(2));
    relation.add_term(Quantity::value("x6@1"), BasePoly::constant(1));
    relation.add_term(Quantity::value("x7@1"), BasePoly::base_pow(1));
    relation.add_term(
        Quantity::Product(ProductTerm::new("x11@0", "x12@0")),
        BasePoly::constant(-1),
    );
    relation.add_term(Quantity::value("x6@0"), BasePoly::constant(-1));
    relation.add_term(Quantity::value("x7@0"), BasePoly::base_pow(1).neg());
    relation.add_term(Quantity::value("x8@0"), BasePoly::base_pow(2).neg());
    relation
}

/// Two explicit iterations of the two-word accumulate recurrence.  The after
/// version of iteration 0 is the before version of iteration 1.
fn two_iteration_accumulation() -> Vec<LinearEquation> {
    let mut first = LinearEquation::zero();
    first.add_term(Quantity::value("x1@1"), BasePoly::base_pow(1));
    first.add_term(Quantity::value("x0@1"), BasePoly::constant(1));
    first.add_term(Quantity::value("p0"), BasePoly::constant(-1));
    first.add_term(Quantity::value("x0@0"), BasePoly::constant(-1));
    first.add_term(Quantity::value("x1@0"), BasePoly::base_pow(1).neg());

    let mut second = LinearEquation::zero();
    second.add_term(Quantity::value("x1@2"), BasePoly::base_pow(1));
    second.add_term(Quantity::value("x0@2"), BasePoly::constant(1));
    second.add_term(Quantity::value("p1"), BasePoly::constant(-1));
    second.add_term(Quantity::value("x0@1"), BasePoly::constant(-1));
    second.add_term(Quantity::value("x1@1"), BasePoly::base_pow(1).neg());
    vec![first, second]
}

// T11.21.7: summing two explicit iterations cancels the intermediate accumulator
// exactly.  `x0@1` and `x1@1` are gone; only the `@0` and `@2` boundaries and the
// two contributions survive, with their exact `Z[B]` coefficients.
#[test]
fn summation_telescopes_the_intermediate_accumulator() {
    let telescoped = telescope_iterations(&two_iteration_accumulation())
        .expect("the two iterations telescope exactly");
    assert!(
        telescoped
            .relation
            .coefficient(&Quantity::value("x0@1"))
            .is_none(),
        "the intermediate low word cancels"
    );
    assert!(
        telescoped
            .relation
            .coefficient(&Quantity::value("x1@1"))
            .is_none(),
        "the intermediate high word cancels"
    );
    assert_eq!(
        telescoped.relation.coefficient(&Quantity::value("x0@2")),
        Some(&BasePoly::constant(1)),
        "the exit low word survives with weight B^0"
    );
    assert_eq!(
        telescoped.relation.coefficient(&Quantity::value("x1@2")),
        Some(&BasePoly::base_pow(1)),
        "the exit high word survives with weight B^1"
    );
    assert_eq!(
        telescoped.relation.coefficient(&Quantity::value("p0")),
        Some(&BasePoly::constant(-1))
    );
    assert_eq!(
        telescoped.relation.coefficient(&Quantity::value("p1")),
        Some(&BasePoly::constant(-1))
    );
    assert_eq!(
        telescoped.cancelled.len(),
        2,
        "exactly the two intermediate versions cancel"
    );
    telescoped
        .certificate
        .check()
        .expect("the telescoping certificate replays over its own iterations");
}

// T11.21.7: the bound is the decoded counter, not a constant.  The counter comes
// from the loop plan, the region from the CFG cycle, and the extent is symbolic.
#[test]
fn the_inner_loop_bound_is_the_decoded_counter() {
    let steps = decoded_inner_loop();
    let plan = analyze_loop(&steps, "arm")
        .expect("the slice decodes")
        .expect("the slice has a loop");
    assert_eq!(plan.counter, "X13", "the decoded induction counter");
    let bound = LoopBound::from_decoded(&steps, "arm", &plan.counter, "N")
        .expect("the decoded counter bounds the loop");
    assert_eq!(bound.counter, "X13");
    assert_eq!(bound.direction, BoundDirection::Down);
    assert_eq!(bound.extent, "N", "the extent is symbolic, not a literal");
    assert!(
        bound.region_blocks >= 1,
        "the CFG cycle has at least one block: {}",
        bound.region_blocks
    );
    assert_eq!(bound.update_offset, 0x14, "the decoded `sub` update");
}

// T11.21.7: the summed certificate replays.  The interior `@1` window is gone and
// the exit window is at the decoded bound; the contribution is the `PartialSum`
// atom, with its coefficient preserved.
#[test]
fn the_summed_certificate_replays() {
    let steps = decoded_inner_loop();
    let bound = LoopBound::from_decoded(&steps, "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let summation = sum_over_bound(&madd_inner_recurrence(), &bound)
        .expect("the window recurrence sums over the decoded bound");
    summation
        .certificate
        .check()
        .expect("the summed certificate replays");
    assert!(
        summation
            .relation
            .coefficient(&Quantity::value("x6@1"))
            .is_none(),
        "the interior window version is eliminated"
    );
    assert_eq!(
        summation.relation.coefficient(&Quantity::value("x6@N")),
        Some(&BasePoly::constant(1))
    );
    assert_eq!(
        summation.relation.coefficient(&Quantity::value("x7@N")),
        Some(&BasePoly::base_pow(1))
    );
    assert_eq!(
        summation.relation.coefficient(&Quantity::value("x8@N")),
        Some(&BasePoly::base_pow(2))
    );
    let aggregate = Quantity::Value(ValueTerm::PartialSum {
        body: Box::new(IndexedExpr::of_quantity(
            &Quantity::Product(ProductTerm::new("x11@0", "x12@0")),
            &IndexVar::new("k"),
            &RegionWrites::unknown(),
        )),
        bound: "N".to_string(),
        outer: None,
    });
    assert_eq!(
        summation.relation.coefficient(&aggregate),
        Some(&BasePoly::constant(-1)),
        "the accumulated contribution is one `PartialSum` atom with the step's sign"
    );
    assert!(
        summation.render_with(Base::Symbol).contains("nsum {k |"),
        "the rendered sum is the benchmark's core `nsum` form: {}",
        summation.render_with(Base::Symbol)
    );
}

// ---------------------------------------------------------------------------
// T11.22.7 -- the summand is a typed indexed expression, not a rendered string
// ---------------------------------------------------------------------------

// T11.22.7: a state read the decoded region writes is read at the binder.  The
// summand therefore renders `x12 k`, not the constant `x12@0`; the old
// `PartialSum { term: quantity.render(), index: "k" }` could never do this.
#[test]
fn the_summand_of_a_varying_operand_depends_on_the_index() {
    let index = IndexVar::new("k");
    let region = RegionWrites::of_written(["x12"]);

    let read = IndexedExpr::of_quantity(&Quantity::value("x12@0"), &index, &region);
    let rendered = read.render_sum("N");
    assert_eq!(rendered, "nsum {k | k < N} (\\k. x12 k)");
    assert!(
        rendered.contains("x12 k"),
        "the written operand is applied to the index: {rendered}"
    );
    assert!(
        !rendered.contains("x12@0"),
        "it is not the constant versioned symbol: {rendered}"
    );

    // In the product the changing operand is indexed and the fixed one is not.
    let product = IndexedExpr::of_quantity(
        &Quantity::Product(ProductTerm::new("x11@0", "x12@0")),
        &index,
        &region,
    );
    let rendered = product.render_sum("N");
    assert!(
        rendered.contains("x12 k"),
        "the written operand varies per iteration: {rendered}"
    );
    assert!(
        rendered.contains("x11@0"),
        "the invariant operand stays fixed: {rendered}"
    );
}

// T11.22.7: an operand the decoded region never writes stays unindexed, and the
// fact that licenses the omission is stored on the read.
#[test]
fn a_loop_invariant_operand_may_stay_unindexed_and_records_why() {
    let index = IndexVar::new("k");
    let region = RegionWrites::of_written(["x12"]);
    let summand = IndexedExpr::of_quantity(&Quantity::value("x11@0"), &index, &region);
    let reads = summand.reads();
    assert_eq!(reads.len(), 1);
    assert!(
        reads[0].index().is_none(),
        "the invariant read is not applied to k"
    );
    assert_eq!(
        reads[0].invariance(),
        Some(&InvarianceFact::NotWrittenInRegion {
            base: "x11".to_string()
        }),
        "the read records why it may stay unindexed"
    );
    assert_eq!(summand.render_sum("N"), "nsum {k | k < N} (\\k. x11@0)");
}

// T11.22.7: substitution is capture-avoiding.  Substituting a term whose free
// variable is the binder name renames the binder:
// `(\k. j + k)[j := k]` becomes `\k'. k + k'`.
#[test]
fn substitution_avoids_capture() {
    let binder = IndexVar::new("k");
    let body = Expr::Add(
        Box::new(Expr::Var("j".to_string())),
        Box::new(Expr::Var("k".to_string())),
    );
    let expr = Expr::bind(binder.clone(), body);
    let substituted = expr.subst(&IndexVar::new("j"), &Expr::Var("k".to_string()));
    let Expr::Bind(new_binder, new_body) = &substituted else {
        panic!("the binder survives substitution: {substituted:?}");
    };
    assert_ne!(
        new_binder, &binder,
        "the binder is renamed to avoid capture"
    );
    assert!(
        substituted.free_vars().contains("k"),
        "the substituted free k is not captured by the binder"
    );
    assert!(
        !substituted.free_vars().contains(new_binder.as_str()),
        "the renamed variable is bound by the outer binder"
    );
    assert_eq!(
        new_body.as_ref(),
        &Expr::Add(
            Box::new(Expr::Var("k".to_string())),
            Box::new(Expr::Var(new_binder.as_str().to_string())),
        ),
        "the substituted term replaces j and the bound k is renamed"
    );
}

// T11.22.7: the renderer emits the kernel form `seq_sum (\k. ...) N` (the shape
// `tools/telescope_check.ml` proves), and the decoded inner loop's loaded
// operand is indexed while the fixed `a[i]` operand is not.
#[test]
fn the_indexed_sum_renders_to_the_kernel_form() {
    let steps = decoded_inner_loop();
    let bound = LoopBound::from_decoded(&steps, "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let region = RegionWrites::from_body(Arch::Arm, &steps);
    assert!(
        region.writes("x12"),
        "the inner loop loads x12 every pass: {:?}",
        region.written()
    );
    assert!(
        !region.writes("x11"),
        "x11 is the fixed a[i] operand: {:?}",
        region.written()
    );
    let summation = sum_over_bound_with_region(&madd_inner_recurrence(), &bound, &region)
        .expect("the window recurrence sums over the decoded bound");
    let rendered = summation.render_with(Base::Symbol);
    println!("inner-loop sum: {rendered}");
    assert!(
        rendered.contains("nsum {k |"),
        "the summand renders to the benchmark's core nsum form: {rendered}"
    );
    assert!(
        rendered.contains("x12 k"),
        "the loaded operand varies per iteration: {rendered}"
    );
    assert!(
        rendered.contains("x11@0"),
        "the invariant operand stays fixed: {rendered}"
    );
}

// T11.22.7: the certificate records the binder and the invariance fact, so a
// checker can rebuild the summand rather than trusting rendered text.
#[test]
fn the_certificate_records_the_index_and_the_invariance_fact() {
    let steps = decoded_inner_loop();
    let bound = LoopBound::from_decoded(&steps, "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let region = RegionWrites::from_body(Arch::Arm, &steps);
    let summation = sum_over_bound_with_region(&madd_inner_recurrence(), &bound, &region)
        .expect("the window recurrence sums over the decoded bound");
    let certificate = &summation.certificate;
    assert_eq!(
        certificate.index.as_str(),
        "k",
        "the certificate records the sum's binder"
    );
    let summand = certificate
        .result
        .terms
        .iter()
        .find_map(|term| match &term.quantity {
            Quantity::Value(value) => value.partial_sum(),
            _ => None,
        })
        .expect("the result carries the typed summand");
    assert_eq!(summand.index().as_str(), "k");
    let invariant = summand
        .reads()
        .into_iter()
        .find(|read| read.index().is_none())
        .expect("the loop-invariant operand is present");
    assert_eq!(
        invariant.invariance(),
        Some(&InvarianceFact::NotWrittenInRegion {
            base: "x11".to_string()
        }),
        "the unindexed read stores the SSA fact that licenses it"
    );
    assert!(
        summand
            .reads()
            .iter()
            .any(|read| read.index().map(IndexVar::as_str) == Some("k")),
        "the changing operand is indexed"
    );
}

// T11.21.7 negative: a counter with no loop, or a non-unit stride, is refused
// rather than treated as a constant bound.
#[test]
fn an_unbounded_or_non_monotone_counter_is_refused() {
    // A counter update with no backward branch: no decoded loop, so no bound.
    let straight = addressed(&[(0x0, "sub", "x13 x13 #1"), (0x4, "ret", "")]);
    assert!(matches!(
        LoopBound::from_decoded(&straight, "arm", "X13", "N"),
        Err(BoundRefusal::NoLoop { .. })
    ));

    // A loop whose counter advances by two: not a monotone unit stride.
    let non_monotone = addressed(&[
        (0x0, "adds", "x6 x6 x14"),
        (0x4, "sub", "x13 x13 #2"),
        (0x8, "cbnz", "x13 0x0"),
        (0xc, "ret", ""),
    ]);
    match LoopBound::from_decoded(&non_monotone, "arm", "X13", "N") {
        Err(BoundRefusal::NonMonotone { counter, .. }) => assert_eq!(counter, "X13"),
        other => panic!("a non-unit stride must be refused, got {other:?}"),
    }

    // A counter that is never advanced also has no bound.
    let never = addressed(&[(0x0, "adds", "x6 x6 x14"), (0x4, "ret", "")]);
    assert!(matches!(
        LoopBound::from_decoded(&never, "arm", "X13", "N"),
        Err(BoundRefusal::CounterNotAdvanced { .. })
    ));
}

// ---------------------------------------------------------------------------
// T11.22.6 -- a certified loop domain, not a caller-supplied extent
// ---------------------------------------------------------------------------

// A terminating countdown loop has a certified domain: the initial value is
// symbolic (`N`), the exit is zero, and the iteration count is the distance from
// the initial value down to zero.  The five conditions are pending obligations.
#[test]
fn a_terminating_countdown_loop_yields_a_certificate() {
    let steps = decoded_inner_loop();
    let certificate = LoopDomainCertificate::from_decoded(&steps, "arm", "X13")
        .expect("the countdown loop has a certified domain");
    assert_eq!(certificate.counter, "X13");
    assert_eq!(certificate.direction, BoundDirection::Down);
    assert_eq!(certificate.exit, ExitBound::Zero);
    assert_eq!(certificate.exit_relation, "nonzero");
    assert_eq!(certificate.test_register, "X13");
    assert_eq!(certificate.region_blocks, 1);
    assert_eq!(certificate.update_offset, 0x14);
    assert_eq!(certificate.exit_offset, 0x18);
    assert_eq!(certificate.iterations, "N", "the distance from N down to 0");
    assert_eq!(certificate.pending_obligations().len(), 5);
    assert!(
        !certificate.is_fully_checked(),
        "the five conditions are pending kernel obligations"
    );
}

// `sub x10,x10,#1; b loop` has a unit update on a cycle but no conditional
// exit, so it never terminates and must be refused.
#[test]
fn a_loop_with_no_conditional_exit_is_refused() {
    let steps = addressed(&[
        (0x0, "sub", "x10 x10 #1"),
        (0x4, "b", "0x0"),
        (0x8, "ret", ""),
    ]);
    match LoopDomainCertificate::from_decoded(&steps, "arm", "X10") {
        Err(LoopDomainRefusal::NoConditionalExit { counter, .. }) => assert_eq!(counter, "X10"),
        other => {
            panic!("a loop with only an unconditional back edge must be refused, got {other:?}")
        }
    }
}

// Two opposing unit updates used to pass because the first was kept.  The
// transition on every path is not single, so the domain is refused.
#[test]
fn two_opposing_updates_are_refused() {
    let steps = addressed(&[
        (0x0, "sub", "x10 x10 #1"),
        (0x4, "add", "x10 x10 #1"),
        (0x8, "cbnz", "x10 0x0"),
        (0xc, "ret", ""),
    ]);
    match LoopDomainCertificate::from_decoded(&steps, "arm", "X10") {
        Err(LoopDomainRefusal::OpposingUpdates { counter, up, down }) => {
            assert_eq!(counter, "X10");
            assert_eq!(up, 1);
            assert_eq!(down, 1);
        }
        other => panic!("opposing updates must be refused, got {other:?}"),
    }
}

// The exit predicate must test the counter (or a copy of it), not an unrelated
// register: `cmp x5,x0; b.ne` leaves the counter `X10` untested.
#[test]
fn an_exit_predicate_on_an_unrelated_register_is_refused() {
    let steps = addressed(&[
        (0x0, "sub", "x10 x10 #1"),
        (0x4, "cmp", "x5 x0"),
        (0x8, "b.ne", "0x0"),
        (0xc, "ret", ""),
    ]);
    match LoopDomainCertificate::from_decoded(&steps, "arm", "X10") {
        Err(LoopDomainRefusal::ExitPredicateUnrelatedToCounter { counter, tested }) => {
            assert_eq!(counter, "X10");
            assert_eq!(tested, "X5");
        }
        other => panic!("an exit on an unrelated register must be refused, got {other:?}"),
    }
}

// A difference test `sub x13,x8,x0; cbnz x13` is a counted loop whose exit
// value is the decoded bound register, not an unrelated test.
#[test]
fn a_difference_exit_test_certifies_a_counted_loop() {
    let steps = addressed(&[
        (0x0, "mov", "x8 #1"),
        (0x4, "add", "x8 x8 #1"),
        (0x8, "sub", "x13 x8 x0"),
        (0xc, "cbnz", "x13 0x4"),
        (0x10, "ret", ""),
    ]);
    let certificate = LoopDomainCertificate::from_decoded(&steps, "arm", "X8")
        .expect("the difference test certifies a counted loop");
    assert_eq!(certificate.counter, "X8");
    assert_eq!(certificate.direction, BoundDirection::Up);
    assert_eq!(certificate.exit, ExitBound::Register("X0".to_string()));
    assert_eq!(certificate.exit_relation, "not_equal");
    assert_eq!(certificate.initial, CounterInitial::Concrete(1));
    assert_eq!(certificate.extent(), "(X0 - 1)");
    assert_eq!(
        certificate.test_register, "X8",
        "the domain is the counter; the difference is how the predicate reaches it"
    );
}

// A counter reused by two loops in one slice is ambiguous whole-slice, and the
// region-scoped decoder selects the loop by its decoded header address.
#[test]
fn a_region_scoped_bound_disambiguates_a_reused_counter() {
    let steps = addressed(&[
        (0x0, "mov", "x8 #0"),
        (0x4, "add", "x8 x8 #1"),
        (0x8, "cmp", "x8 x0"),
        (0xc, "b.lo", "0x4"),
        (0x10, "mov", "x8 #0"),
        (0x14, "add", "x8 x8 #1"),
        (0x18, "sub", "x13 x8 x1"),
        (0x1c, "cbnz", "x13 0x14"),
        (0x20, "ret", ""),
    ]);
    assert!(
        matches!(
            LoopDomainCertificate::from_decoded(&steps, "arm", "X8"),
            Err(LoopDomainRefusal::NonMonotone { .. })
        ),
        "the whole-slice decoder must refuse the reused counter"
    );
    let certificate = LoopDomainCertificate::from_decoded_in_region(&steps, "arm", "X8", 0x14)
        .expect("the second loop is selected by its header");
    assert_eq!(certificate.counter, "X8");
    assert_eq!(certificate.direction, BoundDirection::Up);
    assert_eq!(certificate.exit, ExitBound::Register("X1".to_string()));
    assert_eq!(certificate.exit_relation, "not_equal");
    assert_eq!(certificate.initial, CounterInitial::Concrete(0));
}

// An increasing counter that exits at zero can only reach zero by wrapping, so
// the direction, initial value and bound admit a wraparound.
#[test]
fn a_wraparound_risk_is_refused() {
    let steps = addressed(&[
        (0x0, "add", "x10 x10 #1"),
        (0x4, "cbnz", "x10 0x0"),
        (0x8, "ret", ""),
    ]);
    match LoopDomainCertificate::from_decoded(&steps, "arm", "X10") {
        Err(LoopDomainRefusal::PossibleWraparound { counter, .. }) => assert_eq!(counter, "X10"),
        other => {
            panic!("an increasing counter that exits at zero is a wraparound risk, got {other:?}")
        }
    }
}

// The certificate records the initial value, the exit value and the direction,
// and its derived obligation set is exactly the summation rule's.
#[test]
fn the_bound_certificate_records_initial_exit_and_direction() {
    let steps = decoded_inner_loop();
    let certificate = LoopDomainCertificate::from_decoded(&steps, "arm", "X13")
        .expect("the countdown loop has a certified domain");
    assert_eq!(
        certificate.initial,
        CounterInitial::Symbolic("N".to_string())
    );
    assert_eq!(certificate.exit, ExitBound::Zero);
    assert_eq!(certificate.direction, BoundDirection::Down);
    assert_eq!(certificate.extent(), "N");
    let required = certificate.required_obligations();
    assert_eq!(required.len(), 5, "five termination conditions");
    assert_eq!(
        certificate.pending_obligations(),
        required,
        "nothing is discharged without a kernel verdict"
    );

    // The summation certificate derives the same five obligations for the same
    // loop shape, so the two views cannot drift.
    let bound = LoopBound::from_decoded(&steps, "arm", "X13", "N")
        .expect("the certified domain backs the bound");
    let summation = sum_over_bound(&madd_inner_recurrence(), &bound)
        .expect("the window recurrence sums over the decoded bound");
    assert_eq!(
        required,
        summation
            .certificate
            .required_obligations()
            .expect("the summation rule derives its obligations"),
        "the loop-domain and summation obligation sets agree"
    );
}

// T11.22.8: the bound side conditions are pending obligations, not no-ops.  The
// replay records them and returns them as outstanding; it does not report the
// certificate as checked.
fn summation_certificate() -> tekmerion::tools::arith_derive::SummationCertificate {
    let steps = decoded_inner_loop();
    let bound = LoopBound::from_decoded(&steps, "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    sum_over_bound(&madd_inner_recurrence(), &bound)
        .expect("the window recurrence sums over the decoded bound")
        .certificate
}

#[test]
fn bound_conditions_are_pending_not_discharged() {
    let certificate = summation_certificate();
    let pending = certificate.pending_obligations();
    assert!(
        pending
            .iter()
            .any(|obligation| matches!(obligation, SummationObligation::BoundMonotone { .. })),
        "the monotonicity condition is recorded as pending"
    );
    assert!(
        pending
            .iter()
            .any(|obligation| matches!(obligation, SummationObligation::BoundBounded { .. })),
        "the boundedness condition is recorded as pending"
    );
    let outstanding = certificate.check().expect("the algebra still replays");
    assert_eq!(outstanding.pending(), pending.as_slice());
    assert!(
        !outstanding.is_empty(),
        "the bound conditions are not discharged by the algebraic replay"
    );
}

// T11.24.2: the required set is derived from the rule and its inputs, not from
// the certificate's recorded side conditions.
#[test]
fn the_required_set_is_computed_from_the_rule_and_inputs() {
    let steps = decoded_inner_loop();
    let bound = LoopBound::from_decoded(&steps, "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let expected = vec![
        SummationObligation::BoundMonotone {
            counter: "X13".to_string(),
            direction: BoundDirection::Down,
        },
        SummationObligation::BoundBounded {
            counter: "X13".to_string(),
            region_blocks: bound.region_blocks,
        },
        SummationObligation::CounterAdvanced {
            counter: "X13".to_string(),
        },
        SummationObligation::NoWraparound {
            counter: "X13".to_string(),
            width: 64,
        },
        SummationObligation::TerminationAtBound {
            counter: "X13".to_string(),
            extent: "N".to_string(),
        },
    ];
    let certificate = summation_certificate();
    assert_eq!(
        certificate
            .required_obligations()
            .expect("the rule applies to the recurrence"),
        expected,
        "the exact required set for the decoded summation rule"
    );
    // Clearing both recorded lists does not change what the rule requires.
    let mut tampered = certificate.clone();
    tampered.pending.clear();
    tampered.side_conditions.clear();
    assert_eq!(
        tampered
            .required_obligations()
            .expect("the rule still applies"),
        expected,
        "the required set is independent of the recorded lists"
    );
}

// T11.24.2: deleting a required condition from both the side conditions and the
// pending list no longer removes the obligation.
#[test]
fn removing_a_required_bound_condition_from_both_lists_is_still_refused() {
    let mut certificate = summation_certificate();
    let victim = certificate
        .required_obligations()
        .expect("the rule applies")
        .into_iter()
        .find(|obligation| matches!(obligation, SummationObligation::BoundBounded { .. }))
        .expect("boundedness is required");

    certificate
        .pending
        .retain(|obligation| obligation != &victim);
    certificate.side_conditions.retain(|condition| {
        SummationObligation::from_condition(condition).as_ref() != Some(&victim)
    });

    match certificate.check() {
        Err(SummationRefusal::MissingRequiredObligation { obligation }) => {
            assert_eq!(obligation, victim, "the missing obligation is named");
        }
        other => panic!("deleting the required condition must still be refused, got {other:?}"),
    }
    assert!(
        !certificate.is_fully_checked(),
        "the tampered certificate is not fully checked"
    );
}

// T11.22.9: the summation rule names the kernel theorem it instantiates, and
// the committed binding file carries the same statement digest.  The rule is
// not asserted in prose: `TELESCOPE_STEP` is proved once in
// `tools/telescope_check.ml` and the certificate names it.
#[test]
fn a_summation_certificate_names_the_kernel_telescoping_lemma() {
    use tekmerion::tools::arith_derive::{
        INT_TELESCOPE_STEP_LEMMA, INT_TELESCOPE_WEIGHTED_LEMMA, TELESCOPE_STEP_LEMMA,
        TELESCOPE_WEIGHTED_LEMMA,
    };
    use tekmerion::tools::json::{self, Json};

    fn entry<'a>(lemmas: &'a [Json], id: &str) -> &'a Json {
        lemmas
            .iter()
            .find(|entry| entry.get("id").and_then(Json::as_str) == Some(id))
            .unwrap_or_else(|| panic!("the {id} binding is recorded"))
    }

    let certificate = summation_certificate();
    // The `madd` inner recurrence sums a product with coefficient -1, so it is a
    // signed sum and must name the integer-valued theorem (T11.25.5).
    assert_eq!(
        certificate.domain,
        SumDomain::Signed,
        "the contribution has a negative coefficient"
    );
    assert_eq!(certificate.lemma, INT_TELESCOPE_WEIGHTED_LEMMA);
    assert_eq!(certificate.lemma, KernelLemma::IntTelescope.binding());
    assert_eq!(certificate.lemma.id, "INT_TELESCOPE_WEIGHTED");
    assert_eq!(certificate.lemma.statement_digest.len(), 64);
    assert!(certificate
        .lemma
        .statement_digest
        .chars()
        .all(|c| c.is_ascii_hexdigit()));

    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    assert!(
        root.join("tools/telescope_check.ml").is_file(),
        "the bound proof script is committed"
    );
    let path = root.join("research/axis-a/kernel-lemmas.json");
    let bytes = std::fs::read(&path).expect("the committed kernel-lemma binding is readable");
    let document = json::parse(&bytes).expect("the binding file parses");
    assert_eq!(
        document.get("script").and_then(Json::as_str),
        Some("tools/telescope_check.ml")
    );
    let lemmas = document
        .get("lemmas")
        .and_then(Json::as_array)
        .expect("the binding file lists its lemmas");

    for (id, binding) in [
        ("TELESCOPE_STEP", TELESCOPE_STEP_LEMMA),
        ("TELESCOPE_WEIGHTED", TELESCOPE_WEIGHTED_LEMMA),
        ("INT_TELESCOPE_STEP", INT_TELESCOPE_STEP_LEMMA),
        ("INT_TELESCOPE_WEIGHTED", INT_TELESCOPE_WEIGHTED_LEMMA),
    ] {
        let recorded = entry(lemmas, id);
        assert_eq!(
            recorded.get("statement_sha256").and_then(Json::as_str),
            Some(binding.statement_digest),
            "{id}: the committed digest is the one the certificate carries"
        );
        assert!(
            matches!(recorded.get("hyps"), Some(Json::Num(n)) if *n == 0.0),
            "{id}: the theorem has zero hypotheses"
        );
        match recorded.get("axiom_mask") {
            Some(Json::Arr(mask)) => {
                let ids: Vec<i64> = mask
                    .iter()
                    .map(|entry| match entry {
                        Json::Num(n) => *n as i64,
                        other => panic!("{id}: a mask entry must be a number, got {other:?}"),
                    })
                    .collect();
                assert_eq!(
                    ids,
                    vec![1, 2, 3],
                    "{id}: the standard ETA/SELECT/INFINITY mask"
                );
            }
            other => panic!("{id}: axiom_mask must be an array, got {other:?}"),
        }
        assert_eq!(
            recorded.get("script").and_then(Json::as_str),
            Some("tools/telescope_check.ml")
        );
    }

    // The recursion equations the identity is built on are recorded as well.
    for id in ["NSUM_0", "NSUM_SUC", "INT_NSUM_0", "INT_NSUM_SUC"] {
        let recorded = entry(lemmas, id);
        assert!(
            matches!(recorded.get("hyps"), Some(Json::Num(n)) if *n == 0.0),
            "{id}: the recursion lemma has zero hypotheses"
        );
    }
}

#[test]
fn is_fully_checked_is_false_without_evidence() {
    let certificate = summation_certificate();
    assert!(
        !certificate.is_fully_checked(),
        "a certificate with unproved required obligations is not fully checked"
    );
    let outstanding = certificate.check().expect("the algebra still replays");
    assert!(!outstanding.is_fully_checked());
    assert_eq!(
        outstanding.len(),
        5,
        "the rule requires five obligations: monotone, bounded, advanced, no-wrap, terminates"
    );
}

// T11.25.5: the certificate's `lemma` field is checked, not trusted.  A lemma
// id or digest that is not the committed one for the rule is refused.
#[test]
fn a_certificate_with_a_wrong_lemma_id_is_refused() {
    // The signed `madd` certificate legitimately names the integer theorem.
    // Changing only the id (leaving the digest) is refused.
    let mut certificate = summation_certificate();
    certificate.lemma.id = "TELESCOPE_STEP";
    match certificate.check() {
        Err(SummationRefusal::LemmaMismatch {
            expected, found, ..
        }) => {
            assert_eq!(expected, "INT_TELESCOPE_WEIGHTED");
            assert_eq!(found, "TELESCOPE_STEP");
        }
        other => panic!("a certificate naming the wrong lemma must be refused, got {other:?}"),
    }

    // A forged digest under the correct id is also refused.
    let mut certificate = summation_certificate();
    certificate.lemma.statement_digest =
        "0000000000000000000000000000000000000000000000000000000000000000";
    match certificate.check() {
        Err(SummationRefusal::LemmaMismatch {
            expected, found, ..
        }) => {
            assert_eq!(expected, certificate.lemma.id);
            assert_eq!(found, certificate.lemma.id);
        }
        other => panic!("a certificate with a forged lemma digest must be refused, got {other:?}"),
    }
}

// T11.25.5: a signed sum cannot use the natural-number telescoping theorem.
#[test]
fn a_signed_sum_cannot_use_the_natural_number_lemma() {
    use tekmerion::tools::arith_derive::TELESCOPE_WEIGHTED_LEMMA;

    let mut certificate = summation_certificate();
    assert_eq!(
        certificate.domain,
        SumDomain::Signed,
        "the `madd` contribution has a negative coefficient"
    );
    certificate.lemma = TELESCOPE_WEIGHTED_LEMMA;
    match certificate.check() {
        Err(SummationRefusal::NaturalLemmaForSignedSum { lemma }) => {
            assert_eq!(lemma, "TELESCOPE_WEIGHTED");
        }
        other => panic!("a signed sum must refuse the natural-number lemma, got {other:?}"),
    }
}

// T11.25.5: a signed sum names the integer-valued telescope.
#[test]
fn a_signed_sum_uses_the_integer_telescope() {
    let certificate = summation_certificate();
    assert_eq!(certificate.domain, SumDomain::Signed);
    assert_eq!(certificate.lemma, KernelLemma::IntTelescope.binding());
    assert_eq!(certificate.lemma.id, "INT_TELESCOPE_WEIGHTED");
    assert_eq!(
        certificate.lemma.statement_digest,
        KernelLemma::IntTelescope.statement_digest()
    );
    certificate
        .check()
        .expect("a signed certificate naming the integer theorem replays");
}

// T11.25.5: the committed digest is the one the script proves.  Parse the
// binding file and compare both kernels' id, digest, hypotheses and mask.
#[test]
fn the_committed_lemma_digest_matches_the_script() {
    use tekmerion::tools::json::{self, Json};

    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let script = root.join("tools/telescope_check.ml");
    assert!(script.is_file(), "the bound proof script is committed");
    let script_text = std::fs::read_to_string(&script).expect("the proof script is readable");
    let bytes = std::fs::read(root.join("research/axis-a/kernel-lemmas.json")).expect("readable");
    let document = json::parse(&bytes).expect("the binding file parses");
    let lemmas = document
        .get("lemmas")
        .and_then(Json::as_array)
        .expect("the binding file lists its lemmas");

    for lemma in [KernelLemma::NatTelescope, KernelLemma::IntTelescope] {
        let binding = lemma.binding();
        assert!(
            script_text.contains(&format!("let {} =", binding.id)),
            "{} is defined in the proof script",
            binding.id
        );
        let recorded = lemmas
            .iter()
            .find(|entry| entry.get("id").and_then(Json::as_str) == Some(binding.id))
            .unwrap_or_else(|| panic!("the {} binding is recorded", binding.id));
        assert_eq!(
            recorded.get("statement_sha256").and_then(Json::as_str),
            Some(binding.statement_digest),
            "{}: the committed digest is the one the certificate carries",
            binding.id
        );
        assert!(
            matches!(recorded.get("hyps"), Some(Json::Num(n)) if *n == 0.0),
            "{}: the theorem has zero hypotheses",
            binding.id
        );
        match recorded.get("axiom_mask") {
            Some(Json::Arr(mask)) => {
                let ids: Vec<i64> = mask
                    .iter()
                    .map(|entry| match entry {
                        Json::Num(n) => *n as i64,
                        other => panic!(
                            "{}: a mask entry must be a number, got {other:?}",
                            binding.id
                        ),
                    })
                    .collect();
                assert_eq!(ids, vec![1, 2, 3], "{}: the standard mask", binding.id);
            }
            other => panic!("{}: axiom_mask must be an array, got {other:?}", binding.id),
        }
    }
}

fn obligation_verdict(
    obligation: &SummationObligation,
    context: &SemanticContextId,
) -> CheckedVerdict {
    const OBJECT: &str = "0000000000000000000000000000000000000000000000000000000000000000";
    let conclusion = obligation.proposition_digest();
    let transcript = format!(
        "===VERDICT=== status=checked theorem=SUMMATION_OBLIGATION conclusion_sha256={} \
         hyp=0 frees=0 axiom_mask=1,2,3 object_sha256={OBJECT}\n",
        conclusion.as_str()
    );
    let expected = ExpectedTheorem::new("SUMMATION_OBLIGATION", conclusion.as_str(), OBJECT)
        .with_source(context.as_str());
    adjudicate(
        Some(0),
        true,
        &transcript,
        &expected,
        b"summation obligation",
    )
    .expect("the obligation verdict adjudicates")
}

fn discharge(
    obligation: &SummationObligation,
    context: &SemanticContextId,
) -> DischargedObligation {
    let verdict = obligation_verdict(obligation, context);
    DischargedObligation::from_checked_verdict(&verdict, obligation, context.clone())
        .expect("the verdict proves the obligation in its context")
}

// T11.24.1: only evidence that proves the exact proposition in the exact
// context mints a discharge.  The fields are private (the compile-fail doctest
// on `DischargedObligation` enforces that); at runtime a verdict for another
// context is refused.
#[test]
fn a_hand_constructed_obligation_witness_is_rejected() {
    let certificate = summation_certificate();
    let context = certificate.semantic_context();
    let obligation = certificate.required_obligations().expect("derived")[0].clone();
    let wrong_bound = LoopBound {
        counter: "X0".to_string(),
        direction: BoundDirection::Up,
        extent: "M".to_string(),
        region_blocks: 1,
        update_offset: 0,
    };
    let wrong_context = SemanticContextId::of_bound(64, &wrong_bound, &certificate.program);
    let forged = obligation_verdict(&obligation, &wrong_context);
    assert!(matches!(
        DischargedObligation::from_checked_verdict(&forged, &obligation, context),
        Err(ObligationRefusal::ContextMismatch { .. })
    ));
}

// T11.24.1: a verdict whose theorem proves a different proposition does not
// discharge the obligation.
#[test]
fn a_verdict_for_a_different_proposition_does_not_discharge_it() {
    let certificate = summation_certificate();
    let context = certificate.semantic_context();
    let required = certificate.required_obligations().expect("derived");
    let obligation = required[0].clone();
    let other = obligation_verdict(&required[1], &context);
    assert!(matches!(
        DischargedObligation::from_checked_verdict(&other, &obligation, context),
        Err(ObligationRefusal::PropositionMismatch { .. })
    ));
}

// T11.24.1: a checked verdict for the obligation's proposition in the
// obligation's context discharges exactly that obligation.
#[test]
fn a_checked_verdict_discharges_the_matching_obligation() {
    let mut certificate = summation_certificate();
    let context = certificate.semantic_context();
    let required = certificate.required_obligations().expect("derived");
    let obligation = required[0].clone();
    let witness = discharge(&obligation, &context);
    assert_eq!(witness.obligation(), &obligation.obligation_id());
    assert_eq!(witness.proposition(), &obligation.proposition_digest());
    certificate.witnesses = vec![witness];
    assert!(
        !certificate.pending_obligations().contains(&obligation),
        "the matched obligation is no longer outstanding"
    );
    assert_eq!(
        certificate.pending_obligations().len(),
        4,
        "the other four obligations remain outstanding"
    );
    certificate.witnesses = required
        .iter()
        .map(|obligation| discharge(obligation, &context))
        .collect();
    assert!(
        certificate.is_fully_checked(),
        "evidence for all five required obligations fully checks the certificate"
    );
}

#[test]
fn a_discharged_bound_condition_clears_the_obligation() {
    let mut certificate = summation_certificate();
    let context = certificate.semantic_context();
    let required = certificate.required_obligations().expect("derived");
    assert_eq!(required.len(), 5, "five obligations are required");

    // Only a validated discharge clears an obligation.
    certificate.witnesses = required
        .iter()
        .map(|obligation| discharge(obligation, &context))
        .collect();
    assert!(
        certificate.pending_obligations().is_empty(),
        "the discharges clear the outstanding set"
    );
    let outstanding = certificate.check().expect("the algebra still replays");
    assert!(outstanding.is_empty());
    assert!(outstanding.is_fully_checked());
    assert!(certificate.is_fully_checked());
}

// T11.22.10: `A1 - A0 = p`, `A2 - A1 = p` is not a refusal.  `A1` is interior
// accumulator state and cancels; `p` is a persistent contribution and
// accumulates, yielding `A2 - A0 = 2p`.
fn persistent_iteration(before: &str, after: &str, contribution: &str) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_term(Quantity::value(after), BasePoly::constant(1));
    relation.add_term(Quantity::value(before), BasePoly::constant(-1));
    relation.add_term(Quantity::value(contribution), BasePoly::constant(-1));
    relation
}

#[test]
fn a_persistent_contribution_accumulates_instead_of_refusing() {
    let iterations = vec![
        persistent_iteration("A0", "A1", "p"),
        persistent_iteration("A1", "A2", "p"),
    ];
    let telescoped = telescope_iterations(&iterations)
        .expect("a repeated contribution accumulates instead of being refused");

    assert_eq!(
        telescoped.relation.coefficient(&Quantity::value("A2")),
        Some(&BasePoly::constant(1)),
        "the exit boundary survives"
    );
    assert_eq!(
        telescoped.relation.coefficient(&Quantity::value("A0")),
        Some(&BasePoly::constant(-1)),
        "the entry boundary survives"
    );
    assert_eq!(
        telescoped.relation.coefficient(&Quantity::value("p")),
        Some(&BasePoly::constant(-2)),
        "the persistent contribution accumulates to 2p"
    );
    assert!(
        telescoped
            .relation
            .coefficient(&Quantity::value("A1"))
            .is_none(),
        "the interior accumulator version cancels"
    );
    assert!(
        telescoped.cancelled.contains(&Quantity::value("A1")),
        "A1 is interior state, so it is reported cancelled"
    );
    assert!(
        !telescoped.cancelled.contains(&Quantity::value("p")),
        "the persistent contribution is not reported as interior state"
    );
    telescoped
        .certificate
        .check()
        .expect("the telescoping certificate replays");
}

#[test]
fn an_interior_accumulator_state_still_telescopes() {
    let telescoped = telescope_iterations(&two_iteration_accumulation())
        .expect("the two interior accumulator versions telescope");
    assert!(
        telescoped.cancelled.contains(&Quantity::value("x0@1"))
            && telescoped.cancelled.contains(&Quantity::value("x1@1")),
        "both interior window versions are cancelled"
    );
    assert_eq!(telescoped.cancelled.len(), 2);
    assert!(
        telescoped
            .relation
            .coefficient(&Quantity::value("x0@1"))
            .is_none()
            && telescoped
                .relation
                .coefficient(&Quantity::value("x1@1"))
                .is_none(),
        "the interior state is absent from the result"
    );
}

// ---------------------------------------------------------------------------
// T11.22.1 / T11.23.4 / T11.23.5 -- the overflow channel and the defect operator
// ---------------------------------------------------------------------------

/// A checked verdict for a range condition's canonical proposition, checked in
/// `context`.  It is a token of the *mechanism*: the `madd` range obligation is
/// stated and left pending in production (see the receipt).
fn range_verdict(range: &RangeCondition, context: &SemanticContextId) -> CheckedVerdict {
    let conclusion = range.proposition_digest();
    let transcript = format!(
        "===VERDICT=== status=checked theorem=MADD_OVERFLOW_RANGE_CHECKED \
         conclusion_sha256={} hyp=0 frees=0 axiom_mask=1,2,3 \
         object_sha256={KERNEL_OBJECT}\n",
        conclusion.as_str()
    );
    let expected = ExpectedTheorem::new(
        "MADD_OVERFLOW_RANGE_CHECKED",
        conclusion.as_str(),
        KERNEL_OBJECT,
    )
    .with_source(context.as_str());
    adjudicate(Some(0), true, &transcript, &expected, b"range answer")
        .expect("a checked range verdict")
}

fn overflow_sum(channel: &tekmerion::tools::arith_derive::OverflowChannel) -> Quantity {
    Quantity::Value(ValueTerm::PartialSum {
        body: Box::new(IndexedExpr::of_quantity(
            &Quantity::Overflow(channel.clone()),
            &IndexVar::new("k"),
            &RegionWrites::unknown(),
        )),
        bound: "N".to_string(),
        outer: None,
    })
}

// T11.22.1: the three-word window is `A' + B^3 q = A + x*y`; the overflow is a
// typed channel, not a dropped carry.  The naive recurrence has no channel and
// the exact relation carries it with weight `B^3`.
#[test]
fn the_three_word_accumulator_carries_an_overflow_channel() {
    let naive = madd_inner_recurrence();
    let window = AccumulatorWindow::from_recurrence(&naive)
        .expect("the madd inner recurrence is a three-word window");
    assert_eq!(window.post.len(), 3, "three exit words");
    assert_eq!(window.pre.len(), 3, "three entry words");
    assert_eq!(window.overflow.weight(), 3, "the overflow is past B^3");

    let channel = Quantity::Overflow(window.overflow.clone());
    let exact = window.true_relation();
    assert_eq!(
        exact.coefficient(&channel),
        Some(&BasePoly::base_pow(3)),
        "the exact relation carries the overflow with weight B^3"
    );
    assert!(
        naive.coefficient(&channel).is_none(),
        "the naive recurrence omitted the overflow channel"
    );
    let mut expected = window.naive_relation();
    expected.add_term(channel, BasePoly::base_pow(3));
    assert!(exact.same_as(&expected), "A' + B^3 q = A + x*y exactly");
}

// XCII.324: the x86 top `adc r15, 0x0` writes the carry out, so the composed
// relation names the overflow explicitly as `B^3*c4` (the ARM top `adc` does
// not write the carry, so its relation has no such term).  The window must
// absorb that declared overflow channel rather than classify it as a second
// contribution.
#[test]
fn the_declared_x86_overflow_carry_is_absorbed_by_the_window() {
    let mut exact = madd_inner_recurrence();
    exact.add_term(Quantity::carry_label("c4"), BasePoly::base_pow(3));
    let window = AccumulatorWindow::from_recurrence(&exact)
        .expect("the exact x86 recurrence is a three-word window");
    assert_eq!(window.overflow.weight(), 3, "the overflow is past B^3");
    let mut reconstructed = window.naive_relation();
    reconstructed.add_term(Quantity::carry_label("c4"), BasePoly::base_pow(3));
    assert!(
        reconstructed.same_as(&exact),
        "the window reconstructs the exact relation from its named overflow"
    );

    // The single-contribution check is not weakened: a non-carry positive term
    // at the same weight is still refused with the exact message.
    let mut with_extra = madd_inner_recurrence();
    with_extra.add_term(Quantity::value("noise"), BasePoly::base_pow(3));
    let refused = AccumulatorWindow::from_recurrence(&with_extra)
        .expect_err("a second positive contribution is refused");
    assert_eq!(
        refused.to_string(),
        "the relation is not a covered accumulator window: the recurrence must \
         have exactly one negative contribution"
    );
}

// XCII.324: the x86 `adc r15, 0x0` adds a literal zero; it must not appear in
// the composed relation as a second contribution.  The top carry out remains
// (it is the window's overflow channel).
#[test]
fn a_literal_zero_source_is_dropped_from_the_x86_accumulator_relation() {
    let body = vec![
        step("mul", &["qword ptr [r12]"]),
        step("add", &["r13", "rax"]),
        step("adc", &["r14", "rdx"]),
        step("adc", &["r15", "0x0"]),
    ];
    let BodyComposition::Composed(composed) = compose_body(Arch::X86, &body) else {
        panic!("the x86 accumulator body composes");
    };
    let rendered = composed.render_with(Base::Exp64);
    assert!(
        !rendered.contains("0x0"),
        "the literal zero is not a contribution: {rendered}"
    );
}

// T11.22.1: an unobservable carry is not a nonexistent carry.  Without checked
// range evidence the channel survives; only a proved range condition removes it.
#[test]
fn the_overflow_channel_is_not_dropped_without_a_range_proof() {
    let window =
        AccumulatorWindow::from_recurrence(&madd_inner_recurrence()).expect("a three-word window");
    let transition = window.transition().expect("the exact transition");
    let channel = window.overflow.clone();
    let (kept, outcome) = transition
        .eliminate_overflow(&channel, RangeEvidence::pending(window.range_condition()))
        .expect("a pending condition is still a well-formed obligation");
    assert!(
        matches!(outcome, OverflowElimination::Survives { .. }),
        "a stated-but-unproved range condition does not eliminate the channel"
    );
    assert!(!outcome.is_eliminated());
    assert_eq!(
        kept.relation()
            .coefficient(&Quantity::Overflow(channel.clone())),
        Some(&BasePoly::base_pow(3)),
        "the channel survives into the relation"
    );
    let defect = transition
        .defect(&window.naive_relation())
        .expect("the defect is computable");
    assert_eq!(
        defect.coefficient(&Quantity::Overflow(channel)),
        Some(&BasePoly::base_pow(3).neg()),
        "the dropped channel is exactly the defect, not zero"
    );
}

// T11.23.4: a conserved expression has zero defect under the certified
// transition; the exact relation is conserved by construction.
#[test]
fn the_defect_of_a_conserved_expression_is_zero() {
    let window =
        AccumulatorWindow::from_recurrence(&madd_inner_recurrence()).expect("a three-word window");
    let transition = window.transition().expect("the exact transition");
    let defect = transition
        .defect(transition.relation())
        .expect("the defect is computable");
    assert!(
        defect.is_zero(),
        "the exact relation is conserved: defect `{}`",
        defect.render_with(Base::Symbol, &[])
    );
    // The literal `F(s') - F(s)` of the accumulator is `A' - A`.
    let difference = transition.difference(&window.naive_relation());
    assert!(
        difference
            .quantity_terms()
            .any(|(quantity, _)| matches!(quantity, Quantity::Value(ValueTerm::Name(name)) if name == "x8@1")),
        "the difference names the post-state window"
    );
}

// T11.23.4: the accumulator relation that drops the overflow has defect
// `-B^3 q`, exactly the missing channel.  The coefficient is an exact `Z[B]`
// polynomial: `-B^3 = -2^192`, not a wrapped fixed-width value.
#[test]
fn the_defect_of_the_accumulator_without_overflow_is_minus_b_cubed_q() {
    let window =
        AccumulatorWindow::from_recurrence(&madd_inner_recurrence()).expect("a three-word window");
    let transition = window.transition().expect("the exact transition");
    let channel = Quantity::Overflow(window.overflow.clone());
    let defect = transition
        .defect(&window.naive_relation())
        .expect("the defect is computable");

    let mut expected = LinearEquation::zero();
    expected.add_term(channel.clone(), BasePoly::base_pow(3).neg());
    assert!(
        defect.same_as(&expected),
        "the defect is -B^3 q: `{}`",
        defect.render_with(Base::Symbol, std::slice::from_ref(&channel))
    );
    assert_eq!(
        defect.coefficient(&channel),
        Some(&BasePoly::base_pow(3).neg()),
        "the sign is -B^3"
    );

    // Evaluate the coefficient at B = 2^64: the exact integer is -2^192.
    let b = ExactInt::from_u128(1u128 << 64);
    let b_cubed = b.mul(&b).mul(&b);
    let coefficient = defect.coefficient(&channel).expect("the coefficient");
    let mut evaluated = ExactInt::zero();
    let mut power = ExactInt::one();
    for term in coefficient
        .coeffs()
        .expect("the defect coefficient is Z[B]")
    {
        evaluated = evaluated.add(&term.mul(&power));
        power = power.mul(&b);
    }
    assert_eq!(
        evaluated,
        b_cubed.neg(),
        "B^3 evaluated at 2^64 is 2^192, exactly"
    );
}

// T11.23.4: the derivation step.  The candidate defect is `-B^3 q`; the chosen
// correction set includes the overflow channel, the solved coefficient is the
// exact `-B^3`, and the corrected invariant `I` has zero defect.
#[test]
fn the_defect_operator_recovers_the_overflow_correction() {
    let steps = decoded_inner_loop();
    let bound = LoopBound::from_decoded(&steps, "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let derivation = derive_overflow_correction(&madd_inner_recurrence(), &bound)
        .expect("the defect operator derives the correction");
    derivation
        .check()
        .expect("the correction certificate replays");

    let summed = overflow_sum(&derivation.window.overflow);
    assert!(
        !derivation.defect().is_zero(),
        "the naive relation is not conserved"
    );
    assert_eq!(
        derivation.defect().coefficient(&summed),
        Some(&BasePoly::base_pow(3).neg()),
        "the defect is -B^3 times the summed overflow"
    );

    let chosen = derivation.chosen();
    assert_eq!(chosen.len(), 1, "exactly one correction is used");
    assert_eq!(
        chosen[0].0.source, "overflow",
        "the overflow channel is chosen"
    );
    assert_eq!(
        chosen[0].1,
        &BasePoly::base_pow(3).neg(),
        "the solved coefficient is the exact -B^3"
    );
    assert_eq!(
        chosen[0]
            .1
            .coeffs()
            .expect("the solved coefficient is Z[B]"),
        [
            ExactInt::zero(),
            ExactInt::zero(),
            ExactInt::zero(),
            ExactInt::from_i64(-1)
        ],
        "the coefficient is exact in Z[B]"
    );

    assert!(derivation.certificate.is_conserved());
    assert!(
        derivation
            .invariant()
            .same_as(&derivation.summed_true.relation),
        "I is the exact summed relation"
    );
    assert_eq!(
        derivation.invariant().coefficient(&summed),
        Some(&BasePoly::base_pow(3)),
        "the corrected invariant carries +B^3 * (SUM q)"
    );
    assert_eq!(derivation.range.exponent, 3);
    assert!(
        !derivation.range.lhs.is_zero(),
        "the range obligation names the accumulator and the contribution"
    );
}

// T11.22.1: only checked range evidence eliminates the channel.  The reduced
// transition is exactly the naive (overflow-dropping) relation.
#[test]
fn a_proved_range_condition_eliminates_the_overflow_channel() {
    let window =
        AccumulatorWindow::from_recurrence(&madd_inner_recurrence()).expect("a three-word window");
    let transition = window.transition().expect("the exact transition");
    let channel = window.overflow.clone();
    let range = window.range_condition();
    assert!(range.is_well_formed_for(&channel));

    let bound = LoopBound::from_decoded(&decoded_inner_loop(), "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let context = SemanticContextId::of_bound(64, &bound, &ProgramIdentity::unknown());
    let verdict = range_verdict(&range, &context);
    let evidence = RangeEvidence::checked(range, &verdict, context)
        .expect("the verdict proves the range condition's proposition");
    assert!(evidence.is_checked());
    let (reduced, outcome) = transition
        .eliminate_overflow(&channel, evidence)
        .expect("checked evidence eliminates the channel");
    assert!(outcome.is_eliminated());
    assert!(matches!(
        outcome,
        OverflowElimination::Eliminated { ref theorem, .. }
            if theorem.theorem() == "MADD_OVERFLOW_RANGE_CHECKED"
    ));
    assert!(
        reduced
            .relation()
            .coefficient(&Quantity::Overflow(channel))
            .is_none(),
        "the eliminated channel is gone"
    );
    assert!(
        reduced.relation().same_as(&window.naive_relation()),
        "with the range proved, the relation is the naive one"
    );
}

// T11.25.3: a checked verdict for an unrelated proposition must not discharge
// the range condition.  Before the fix, `RangeEvidence::checked` accepted any
// `CheckedVerdict`, so an unrelated theorem could eliminate the overflow.
#[test]
fn a_verdict_for_a_different_proposition_cannot_discharge_a_range_condition() {
    let window =
        AccumulatorWindow::from_recurrence(&madd_inner_recurrence()).expect("a three-word window");
    let range = window.range_condition();
    let other = RangeCondition {
        lhs: range.lhs.clone(),
        exponent: range.exponent + 1,
    };
    let bound = LoopBound::from_decoded(&decoded_inner_loop(), "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let context = SemanticContextId::of_bound(64, &bound, &ProgramIdentity::unknown());
    let unrelated = range_verdict(&other, &context);
    assert!(matches!(
        RangeEvidence::checked(range, &unrelated, context),
        Err(ObligationRefusal::PropositionMismatch { .. })
    ));
}

// T11.25.3: a verdict that proves exactly the range condition's canonical
// proposition, in the same context, discharges it.
#[test]
fn a_matching_verdict_discharges_the_range_condition() {
    let window =
        AccumulatorWindow::from_recurrence(&madd_inner_recurrence()).expect("a three-word window");
    let range = window.range_condition();
    let bound = LoopBound::from_decoded(&decoded_inner_loop(), "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let context = SemanticContextId::of_bound(64, &bound, &ProgramIdentity::unknown());
    let verdict = range_verdict(&range, &context);
    let evidence = RangeEvidence::checked(range.clone(), &verdict, context.clone())
        .expect("the verdict proves the range condition");
    assert!(evidence.is_checked(), "matching evidence is checked");
    let discharge = evidence
        .discharge()
        .expect("matching evidence carries a discharge");
    assert_eq!(discharge.proposition(), &range.proposition_digest());
    assert_eq!(discharge.context(), &context);
}

// T11.25.3: range evidence and initialisation evidence are constructed through
// the same type (`DischargedObligation` over the unified `Evidence` record).
#[test]
fn one_evidence_model_is_used_for_range_and_initialisation() {
    let window =
        AccumulatorWindow::from_recurrence(&madd_inner_recurrence()).expect("a three-word window");
    let range = window.range_condition();
    let bound = LoopBound::from_decoded(&decoded_inner_loop(), "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let range_context = SemanticContextId::of_bound(64, &bound, &ProgramIdentity::unknown());
    let range_verdict = range_verdict(&range, &range_context);
    let range_discharge =
        DischargedObligation::from_checked_verdict(&range_verdict, &range, range_context)
            .expect("the range proposition is discharged");

    let init = InitialisationObligation::new(ProgramPointId::preamble(), StateVersionId::initial());
    let init_context = SemanticContextId::of_initialisation(&init);
    let init_verdict = initialisation_verdict(&init);
    let init_discharge =
        DischargedObligation::from_checked_verdict(&init_verdict, &init, init_context)
            .expect("the initialisation proposition is discharged");

    // Both are the same evidence type and expose the same proposition/context
    // identity fields.
    assert_eq!(range_discharge.proposition(), &range.proposition_digest());
    assert_eq!(init_discharge.proposition(), &init.proposition_digest());
    assert_eq!(
        range_discharge.obligation(),
        &range.obligation_id(),
        "the range obligation id is derived from the same formal statement"
    );
    assert_eq!(
        init_discharge.obligation(),
        &ObligationId::preamble_initialization()
    );
}

// T11.25.4: two binaries that share the entire loop shape still have different
// semantic contexts, because the context binds the program identity.
#[test]
fn two_different_binaries_with_the_same_bound_shape_have_different_contexts() {
    let bound = LoopBound::from_decoded(&decoded_inner_loop(), "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let binary_a = ProgramIdentity::of_binary("aa".repeat(32));
    let binary_b = ProgramIdentity::of_binary("bb".repeat(32));
    let context_a = SemanticContextId::of_bound(64, &bound, &binary_a);
    let context_b = SemanticContextId::of_bound(64, &bound, &binary_b);
    assert_ne!(
        context_a, context_b,
        "a shared loop shape does not make two programs the same context"
    );
    assert_eq!(
        context_a,
        SemanticContextId::of_bound(64, &bound, &binary_a),
        "the same identity gives the same context"
    );
    // The verification region, ISA model, dependencies and state mapping are
    // part of the identity too, so changing any of them changes the context.
    let mut moved = binary_a.clone();
    moved.region_entry = 0x10;
    assert_ne!(context_a, SemanticContextId::of_bound(64, &bound, &moved));
    let mut mapped = binary_a.clone();
    mapped
        .state_mapping
        .push(("carry".to_string(), "CF".to_string()));
    assert_ne!(context_a, SemanticContextId::of_bound(64, &bound, &mapped));
}

// T11.25.4: the proposition digest is over the canonical typed formal
// statement, not over the descriptive sentence.  The sentence differs from the
// canonical form; the digest equals the SHA-256 of the canonical form, and a
// change of a typed field changes it.
#[test]
fn a_statement_digest_changes_when_the_formal_statement_changes_not_when_prose_changes() {
    let a = SummationObligation::TerminationAtBound {
        counter: "X13".to_string(),
        extent: "N".to_string(),
    };
    let b = SummationObligation::TerminationAtBound {
        counter: "X13".to_string(),
        extent: "N".to_string(),
    };
    assert_eq!(
        a.proposition_digest(),
        b.proposition_digest(),
        "the same formal statement has the same digest"
    );
    assert_ne!(
        a.statement(),
        a.render(),
        "the canonical statement and the descriptive sentence are distinct"
    );
    assert_eq!(
        a.proposition_digest().as_str(),
        sha256_hex(a.statement().as_bytes()),
        "the digest is the SHA-256 of the canonical statement"
    );
    assert_ne!(
        a.proposition_digest().as_str(),
        sha256_hex(a.render().as_bytes()),
        "the descriptive sentence is not what is hashed"
    );
    let changed = SummationObligation::TerminationAtBound {
        counter: "X13".to_string(),
        extent: "M".to_string(),
    };
    assert_ne!(
        a.proposition_digest(),
        changed.proposition_digest(),
        "changing the extent is a different formal statement"
    );
}

// T11.25.4: evidence checked in one context cannot discharge an obligation in
// another.  The refusal is at the evidence boundary, not at elimination.
#[test]
fn a_context_mismatch_is_refused() {
    let certificate = summation_certificate();
    let obligation = certificate.required_obligations().expect("derived")[0].clone();
    let context_a = certificate.semantic_context();

    let mut other_bound = certificate.bound.clone();
    other_bound.region_blocks += 1;
    let mut other_program = certificate.program.clone();
    other_program.binary_digest = "cc".repeat(32);
    let context_b =
        SemanticContextId::of_bound(certificate.base_bits, &other_bound, &other_program);
    let verdict = obligation_verdict(&obligation, &context_a);
    assert!(matches!(
        DischargedObligation::from_checked_verdict(&verdict, &obligation, context_b),
        Err(ObligationRefusal::ContextMismatch { .. })
    ));

    let window =
        AccumulatorWindow::from_recurrence(&madd_inner_recurrence()).expect("a three-word window");
    let range = window.range_condition();
    let bound = LoopBound::from_decoded(&decoded_inner_loop(), "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let range_context = SemanticContextId::of_bound(64, &bound, &ProgramIdentity::unknown());
    let mut wrong_program = ProgramIdentity::unknown();
    wrong_program.binary_digest = "dd".repeat(32);
    let wrong_context = SemanticContextId::of_bound(64, &bound, &wrong_program);
    let range_verdict = range_verdict(&range, &range_context);
    assert!(matches!(
        RangeEvidence::checked(range, &range_verdict, wrong_context),
        Err(ObligationRefusal::ContextMismatch { .. })
    ));
}

// ---------------------------------------------------------------------------
// T11.25.1 / T11.25.2 / T11.25.6 -- split the defect operator, discover the
// correction from primitive facts, characterise the correction problem
// ---------------------------------------------------------------------------

/// The accumulator state expression `A = x6 + B*x7 + B^2*x8` in `version`.
fn accumulator_expression(version: usize) -> StateExpression {
    let mut relation = LinearEquation::zero();
    relation.add_term(
        Quantity::value(format!("x6@{version}")),
        BasePoly::constant(1),
    );
    relation.add_term(
        Quantity::value(format!("x7@{version}")),
        BasePoly::base_pow(1),
    );
    relation.add_term(
        Quantity::value(format!("x8@{version}")),
        BasePoly::base_pow(2),
    );
    StateExpression::new(relation)
}

/// The true composed `madd` transition `A' + B^3*q = A + x11*x12`, with the
/// post accumulator words as outputs.  This is only the *target* the primitive
/// facts compose to; the discovery path never receives it.
fn madd_semantic_transition() -> SemanticTransition {
    let mut relation = LinearEquation::zero();
    relation.add_term(Quantity::value("x6@1"), BasePoly::constant(1));
    relation.add_term(Quantity::value("x7@1"), BasePoly::base_pow(1));
    relation.add_term(Quantity::value("x8@1"), BasePoly::base_pow(2));
    relation.add_term(Quantity::value("q"), BasePoly::base_pow(3));
    relation.add_term(Quantity::value("x6@0"), BasePoly::constant(-1));
    relation.add_term(Quantity::value("x7@0"), BasePoly::base_pow(1).neg());
    relation.add_term(Quantity::value("x8@0"), BasePoly::base_pow(2).neg());
    relation.add_term(
        Quantity::Product(ProductTerm::new("x11@0", "x12@0")),
        BasePoly::constant(-1),
    );
    SemanticTransition::new(
        relation,
        vec![
            Quantity::value("x6@1"),
            Quantity::value("x7@1"),
            Quantity::value("x8@1"),
        ],
    )
    .expect("the accumulator words are the post-state outputs")
}

/// The naive invariant `F = A' - A - x11*x12`, already stated over two states.
fn naive_madd_invariant() -> StateExpression {
    let mut relation = LinearEquation::zero();
    relation.add_term(Quantity::value("x6@1"), BasePoly::constant(1));
    relation.add_term(Quantity::value("x7@1"), BasePoly::base_pow(1));
    relation.add_term(Quantity::value("x8@1"), BasePoly::base_pow(2));
    relation.add_term(Quantity::value("x6@0"), BasePoly::constant(-1));
    relation.add_term(Quantity::value("x7@0"), BasePoly::base_pow(1).neg());
    relation.add_term(Quantity::value("x8@0"), BasePoly::base_pow(2).neg());
    relation.add_term(
        Quantity::Product(ProductTerm::new("x11@0", "x12@0")),
        BasePoly::constant(-1),
    );
    StateExpression::new(relation)
}

fn instruction(mnemonic: &str) -> FactOrigin {
    FactOrigin::Instruction {
        mnemonic: mnemonic.to_string(),
    }
}

/// The primitive per-instruction facts for the `madd` inner slice:
///
/// ```text
/// mul  x14, x11, x12 : x14 - x11*x12 = 0
/// adds x6, x6, x14   : x6' + B*c1 = x6 + x14
/// adcs x7, x7, xzr   : x7' + B*c2 = x7 + c1
/// adc  x8, x8, xzr   : x8' + B*q  = x8 + c2
/// ```
///
/// `q` is the carry out of the top word: the overflow the two-source additions
/// leave.  Every equation is one instruction's semantic relation, nothing else.
fn primitive_madd_facts() -> CertifiedFactSet {
    let value = Quantity::value;
    let b = BasePoly::base_pow;
    let mut facts = Vec::new();

    let mut adds = LinearEquation::zero();
    adds.add_term(value("x6@1"), BasePoly::constant(1));
    adds.add_term(value("c1"), b(1));
    adds.add_term(value("x6@0"), BasePoly::constant(-1));
    adds.add_term(value("x14"), BasePoly::constant(-1));
    facts.push(CertifiedFact {
        origin: instruction("adds"),
        relation: adds,
        defines: Some(value("x6@1")),
    });

    let mut adcs = LinearEquation::zero();
    adcs.add_term(value("x7@1"), BasePoly::constant(1));
    adcs.add_term(value("c2"), b(1));
    adcs.add_term(value("x7@0"), BasePoly::constant(-1));
    adcs.add_term(value("c1"), BasePoly::constant(-1));
    facts.push(CertifiedFact {
        origin: instruction("adcs"),
        relation: adcs,
        defines: Some(value("x7@1")),
    });

    let mut adc = LinearEquation::zero();
    adc.add_term(value("x8@1"), BasePoly::constant(1));
    adc.add_term(value("q"), b(1));
    adc.add_term(value("x8@0"), BasePoly::constant(-1));
    adc.add_term(value("c2"), BasePoly::constant(-1));
    facts.push(CertifiedFact {
        origin: instruction("adc"),
        relation: adc,
        defines: Some(value("x8@1")),
    });

    let mut mul = LinearEquation::zero();
    mul.add_term(value("x14"), BasePoly::constant(1));
    mul.add_term(
        Quantity::Product(ProductTerm::new("x11@0", "x12@0")),
        BasePoly::constant(-1),
    );
    facts.push(CertifiedFact {
        origin: instruction("mul"),
        relation: mul,
        defines: Some(value("x14")),
    });

    CertifiedFactSet::new(facts).expect("the primitive facts admit unit pivots")
}

fn single_term(quantity: &str, coefficient: BasePoly) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_term(Quantity::value(quantity), coefficient);
    relation
}

/// Render a linear form as a signed sum, for the discovery diagnostics.
fn render_form(relation: &LinearEquation) -> String {
    relation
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

// T11.25.2: the literal `F(s') - F(s)` keeps both state versions and reduces
// nothing.  `A' - A` still names `x8@1` and `x8@0`.
#[test]
fn the_unreduced_difference_retains_both_state_versions() {
    let difference = transition_difference(&accumulator_expression(0), &madd_semantic_transition());
    assert!(
        difference.retains_state_versions(),
        "the unreduced difference keeps @0 and @1"
    );
    assert!(difference
        .expression()
        .coefficient(&Quantity::value("x8@1"))
        .is_some());
    assert!(difference
        .expression()
        .coefficient(&Quantity::value("x8@0"))
        .is_some());
    assert!(difference.mentions_state_version());
}

// T11.25.2: reduction modulo the primitive facts moves `A' - A` to the
// pre/input residual `x11*x12 - B^3*q`; no state value survives.
#[test]
fn reduction_eliminates_both_state_versions() {
    let difference = transition_difference(&accumulator_expression(0), &madd_semantic_transition());
    let residual = reduce_residual(&difference, &primitive_madd_facts());
    assert!(
        !residual.mentions_state_version(),
        "no @0/@1 state value survives: `{}`",
        residual.relation().render_with(Base::Symbol, &[])
    );
    assert!(!residual.is_zero());
    assert_eq!(
        residual.relation().coefficient(&Quantity::value("q")),
        Some(&BasePoly::base_pow(3).neg()),
        "the overflow carries weight -B^3"
    );
}

// T11.25.1: start from primitive per-instruction facts only.  The defect of the
// naive invariant is `-B^3*q`, the solver selects the overflow quantity `q`
// itself, the coefficient is exactly `-B^3`, and `D_T I = 0`.
#[test]
fn the_overflow_correction_is_discovered_from_primitive_facts() {
    let facts = primitive_madd_facts();
    assert!(
        facts.all_instruction_relations(),
        "the input fact set holds only per-instruction relations"
    );

    let discovery = discover_primitive_correction(&naive_madd_invariant(), &facts)
        .expect("the primitive facts admit discovery");

    let expected = single_term("q", BasePoly::base_pow(3).neg());
    println!("discovery: defect = `{}`", render_form(&discovery.defect));
    println!("discovery: outcome = {:?}", discovery.outcome);
    assert!(
        discovery.defect.same_as(&expected),
        "the defect is -B^3*q: `{}`",
        discovery.defect.render_with(Base::Symbol, &[])
    );

    match &discovery.outcome {
        CorrectionOutcome::Discovered {
            coefficients,
            corrections,
        } => {
            println!(
                "discovery: selected correction = `{}` with coefficient `{}`",
                corrections[0].render(),
                coefficients[0].render(Base::Symbol)
            );
            assert_eq!(
                corrections.as_slice(),
                &[Quantity::value("q")],
                "the overflow quantity is selected, not a supplied channel"
            );
            assert_eq!(
                coefficients.as_slice(),
                &[BasePoly::base_pow(3).neg()],
                "the coefficient is exactly -B^3"
            );
        }
        other => panic!("expected a discovery, got {other:?}"),
    }

    let invariant = discovery
        .invariant
        .expect("a discovered correction yields an invariant");
    assert_eq!(
        invariant.coefficient(&Quantity::value("q")),
        Some(&BasePoly::base_pow(3)),
        "the corrected invariant carries +B^3*q"
    );
    println!("discovery: invariant = `{}`", render_form(&invariant));
    let residual = discovery
        .residual
        .expect("the discovery replays the residual");
    println!("discovery: D_T I = `{}`", render_form(&residual));
    assert!(
        residual.is_zero(),
        "D_T I = 0: `{}`",
        residual.render_with(Base::Symbol, &[])
    );
}

// T11.25.1: the discovery entry point has no parameter for a pre-built corrected
// relation; it runs from the naive invariant and the primitive fact set alone.
#[test]
fn a_pre_built_corrected_relation_is_not_required() {
    let facts = primitive_madd_facts();
    let discovery = discover_primitive_correction(&naive_madd_invariant(), &facts)
        .expect("discovery runs from primitive facts alone");
    assert!(matches!(
        discovery.outcome,
        CorrectionOutcome::Discovered { .. }
    ));
}

// T11.25.6: `d` not in `im M` is a distinct `NoCorrection`, not a zero.
#[test]
fn an_uncorrectable_defect_reports_no_correction() {
    let target = single_term("q", BasePoly::base_pow(3).neg());
    let channels = vec![CorrectionChannel {
        quantity: Quantity::value("c1"),
        defect: single_term("c1", BasePoly::constant(1)),
    }];
    let outcome = solve_correction_channels(&target, &channels);
    println!("uncorrectable: outcome = {outcome:?}");
    assert_eq!(outcome, CorrectionOutcome::NoCorrection);
}

// T11.25.6: a solution exists but `ker M != {0}`; the free direction is named.
#[test]
fn a_non_unique_correction_reports_its_free_directions() {
    let target = single_term("q", BasePoly::base_pow(3).neg());
    let channels = vec![
        CorrectionChannel {
            quantity: Quantity::value("q"),
            defect: single_term("q", BasePoly::constant(1)),
        },
        CorrectionChannel {
            quantity: Quantity::value("bq"),
            defect: single_term("q", BasePoly::base_pow(1)),
        },
    ];
    let outcome = solve_correction_channels(&target, &channels);
    println!("non-unique: outcome = {outcome:?}");
    match outcome {
        CorrectionOutcome::NonUnique { free } => {
            assert!(!free.is_empty(), "the free directions are reported");
            assert!(
                free.contains(&Quantity::value("q")),
                "the shared quantity is free: {free:?}"
            );
        }
        other => panic!("expected a non-unique correction, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// T11.26.1 -- outer-loop composition and the ARM `madd` diagonal
// ---------------------------------------------------------------------------

/// The real decoded ARM `bignum_madd` (s2n-bignum, `arm/generic/bignum_madd.S`),
/// straight from `llvm-objdump -d`.  The inner loop accumulates product
/// diagonals `x[i] * y[k-i]`; the outer counter `X9` indexes the destination.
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
    let steps = parse_disassembly(text);
    assert!(
        steps.len() >= 30,
        "the madd slice decodes: {} steps",
        steps.len()
    );
    steps
}

/// T11.30.4: the returned register is derived from the carried endpoint and the
/// decoded return transition (`mov x0,x6`), not embedded as a literal.
#[test]
fn the_returned_register_is_derived_from_the_endpoint() {
    let steps = madd_slice();
    let ret = steps
        .iter()
        .position(|s| s.mnemonic == "ret")
        .expect("the decoded slice returns");
    let transition =
        derive_return_transition(&steps, ret, Arch::Arm).expect("the terminal move is decoded");
    assert_eq!(transition.returned, "X0", "x0 is the ABI return register");
    assert_eq!(transition.endpoint, "X6", "the carried low word is x6");
    assert_eq!(
        transition.endpoint_high.as_deref(),
        Some("X7"),
        "the carried high word is the register moved into x6"
    );

    // The register is read from the instruction, not fixed: change the return
    // move's destination and the derived returned register follows it.
    let mut moved = madd_slice();
    for step in &mut moved {
        if step.mnemonic == "mov"
            && step.operands.len() == 2
            && step.operands[0] == "x0"
            && step.operands[1] == "x6"
        {
            step.operands[0] = "x5".to_string();
        }
    }
    let ret = moved
        .iter()
        .position(|s| s.mnemonic == "ret")
        .expect("the mutated slice returns");
    let moved_transition = derive_return_transition(&moved, ret, Arch::Arm)
        .expect("the mutated terminal move is decoded");
    assert_eq!(moved_transition.returned, "X5");
    assert_eq!(moved_transition.endpoint, "X6");
}

/// T11.30.4: the same derivation runs on the x86 backend.  A different ABI
/// register (`RAX` rather than `X0`) and different register names need only the
/// x86 backend, not a second proof architecture.
#[test]
fn a_different_abi_register_is_supported_without_a_new_architecture() {
    let step = |address: i64, mnemonic: &str, operands: &[&str]| Step {
        index: 0,
        mnemonic: mnemonic.to_string(),
        operands: operands.iter().map(|o| o.to_string()).collect(),
        raw: String::new(),
        address,
    };
    // The decoded x86 epilogue: `mov r13,r14` rotates the carried pair and
    // `mov rax,r13` returns the low word.  The pops are the ABI epilogue.
    let steps = vec![
        step(0x76, "mov", &["r13", "r14"]),
        step(0x79, "mov", &["r14", "r15"]),
        step(0x85, "mov", &["rax", "r13"]),
        step(0x88, "pop", &["r15"]),
        step(0x8a, "pop", &["r14"]),
        step(0x92, "ret", &[]),
    ];
    let ret = steps.iter().position(|s| s.mnemonic == "ret").unwrap();
    let transition =
        derive_return_transition(&steps, ret, Arch::X86).expect("the x86 terminal move is decoded");
    assert_eq!(transition.returned, "RAX");
    assert_eq!(transition.endpoint, "R13");
    assert_eq!(transition.endpoint_high.as_deref(), Some("R14"));

    // A different ABI return register is read from the decoded move; no new
    // architecture is involved.
    let mut other = steps.clone();
    for step in &mut other {
        if step.mnemonic == "mov"
            && step.operands.len() == 2
            && step.operands[0] == "rax"
            && step.operands[1] == "r13"
        {
            step.operands[0] = "rbx".to_string();
        }
    }
    let ret = other.iter().position(|s| s.mnemonic == "ret").unwrap();
    let other_transition = derive_return_transition(&other, ret, Arch::X86)
        .expect("the mutated x86 terminal move is decoded");
    assert_eq!(other_transition.returned, "RBX");
    assert_eq!(other_transition.endpoint, "R13");
}

/// The decoded inner slice (0x50..0x6c) and the summed inner summary.
fn madd_inner_summary(steps: &[Step]) -> (Summation, OuterLoopContract, Vec<Step>) {
    let inner: Vec<Step> = steps
        .iter()
        .filter(|step| (0x50..0x6c).contains(&step.address))
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => panic!("the madd inner body must compose: {missing}"),
    };
    let bound = LoopBound::from_decoded(steps, "arm", "x10", "N")
        .expect("the decoded inner counter bounds the inner loop");
    let summation = sum_over_bound(&composed.relation, &bound)
        .expect("the inner recurrence sums over the decoded bound");
    let contract = OuterLoopContract::from_decoded(steps, "arm", "x9", "x10", "P", "N")
        .expect("the outer contract is decoded from the CFG");
    (summation, contract, inner)
}

/// T11.26.1: the positional weight is *derived* from the decoded addresses.
/// The routine accumulates product diagonals, so the two operand indices sum to
/// the outer counter `x9` (`i + j = k`), not a row-wise schoolbook order.
#[test]
fn the_outer_index_relationship_is_derived_from_the_decoded_addresses() {
    let steps = madd_slice();
    let relation = OuterIndexRelation::derive(&steps, "arm", "x9", "x10")
        .expect("the decoded addresses determine the diagonal");

    assert_eq!(
        relation.dest_index, "x9",
        "the store indexes z by the outer counter"
    );
    assert_eq!(relation.store_base, "x1");
    assert_eq!(relation.positional_exponent, "x9");
    assert_eq!(
        relation.positional_offset, 0,
        "the ARM indexed store writes B^x9 with no positional offset"
    );
    assert!(
        relation.sum.is_symbol("x9"),
        "the operand indices sum to the outer counter: {}",
        relation.sum.render()
    );
    assert_eq!(
        relation.operand_left.add(&relation.operand_right),
        LimbIndex::symbol("x9")
    );
    // The two indices move in opposite directions: one decreases with the inner
    // counter, the other increases.  A row-wise schoolbook order would freeze
    // one of them.
    assert_eq!(relation.operand_left.coefficient("x10"), -1);
    assert_eq!(relation.operand_right.coefficient("x10"), 1);
    // `i = x12 - x10`, `j = x9 - x12 + x10`, so `i + j = x9` and the weight is
    // `B^(i+j)` for every inner step of the outer pass.
    assert_eq!(
        relation.operand_left,
        LimbIndex::symbol("x12").sub(&LimbIndex::symbol("x10"))
    );
    assert_eq!(
        relation.operand_right,
        LimbIndex::symbol("x9")
            .sub(&LimbIndex::symbol("x12"))
            .add(&LimbIndex::symbol("x10"))
    );
    assert!(
        relation.inner_region_blocks >= 1,
        "the inner loop has a CFG region"
    );
    assert!(
        relation.outer_region_blocks >= relation.inner_region_blocks,
        "the inner region is nested in the outer one ({} vs {})",
        relation.inner_region_blocks,
        relation.outer_region_blocks
    );
}

/// T11.26.1: the inner loop summary is an explicit premise of the outer
/// certificate; removing it is refused, and the outer transition is the other.
#[test]
fn the_inner_summary_is_a_premise_of_the_outer_certificate() {
    let steps = madd_slice();
    let (summation, contract, _inner) = madd_inner_summary(&steps);
    let outer = compose_outer(&summation, &contract)
        .expect("the inner summary composes into the outer loop");
    outer.check().expect("the outer certificate replays");

    let has_inner = outer
        .certificate
        .premises
        .iter()
        .any(|premise| match premise {
            OuterPremise::InnerSummary { relation, .. } => {
                relation.relation().same_as(&summation.relation)
            }
            _ => false,
        });
    assert!(has_inner, "the inner summary is recorded as a premise");
    assert!(
        outer
            .certificate
            .premises
            .iter()
            .any(|premise| matches!(premise, OuterPremise::OuterTransition { .. })),
        "the outer transition is recorded as the other premise"
    );

    // A certificate without the inner summary premise does not replay.
    let mut tampered = outer.certificate.clone();
    tampered
        .premises
        .retain(|premise| !matches!(premise, OuterPremise::InnerSummary { .. }));
    assert_eq!(
        tampered.check(),
        Err(OuterCompositionRefusal::InnerSummaryMissing)
    );
}

/// T11.26.1: the certificate records the positional weight and the accumulator
/// channels; the weighted telescope puts every contribution under `B^k`.
#[test]
fn the_outer_certificate_records_the_positional_weight() {
    let steps = madd_slice();
    let (summation, contract, _inner) = madd_inner_summary(&steps);
    let outer = compose_outer(&summation, &contract)
        .expect("the inner summary composes into the outer loop");

    assert_eq!(outer.certificate.positional.outer_index, "x9");
    assert_eq!(outer.certificate.positional.exponent, "x9");
    assert_eq!(outer.certificate.positional.render(), "B^x9");
    assert_eq!(outer.certificate.positional.operand_sum, "x9");

    // The accumulator channels are recorded: `x6/x7/x8` written by the inner
    // carry chain, `x6/x7/x9` carried across the outer back edge.
    let accumulator: Vec<String> = outer
        .certificate
        .accumulator
        .iter()
        .map(|quantity| quantity.render())
        .collect();
    let carried: Vec<String> = outer
        .certificate
        .carried
        .iter()
        .map(|quantity| quantity.render())
        .collect();
    assert_eq!(accumulator, vec!["x6", "x7", "x8"]);
    assert_eq!(carried, vec!["x6", "x7", "x9"]);
    assert_eq!(contract.carry_words(), vec!["x6", "x7"]);

    // The weighted result carries `B^k` on each contribution and a weighted
    // endpoint at the outer bound.
    let rendered = outer.render_relation(Base::Symbol);
    assert!(
        rendered.contains("nsum {x9 | x9 < P} (\\x9. 2 EXP (64 * x9)"),
        "each outer contribution is weighted by B^k: {rendered}"
    );
    assert!(
        rendered.contains("2 EXP (64 * P)"),
        "the carry endpoint is weighted by B^P: {rendered}"
    );
}

/// XCII.309: the `-1` positional offset is now a supported change of variable,
/// so it no longer refuses at the weighted renderer.  This synthetic ARM
/// contract forces an offset of `-1` on a decoded sum `x9` that is not `x9 - 1`,
/// so it refuses later at the destination-index check, never at
/// `PositionalOffsetUnsupported`.
#[test]
fn a_minus_one_positional_offset_no_longer_refuses_at_the_renderer() {
    let steps = madd_slice();
    let (summation, mut contract, _inner) = madd_inner_summary(&steps);
    contract.index.positional_offset = -1;
    match compose_outer(&summation, &contract) {
        Err(OuterCompositionRefusal::PositionalOffsetUnsupported { counter, offset }) => {
            panic!(
                "the -1 reindex is supported; it must not refuse at the renderer (counter {counter}, offset {offset})"
            );
        }
        Err(OuterCompositionRefusal::PositionalWeightNotDerived { detail }) => {
            assert!(
                detail.contains("not the destination index"),
                "the later index check names the shifted destination: {detail}"
            );
        }
        other => panic!("expected the later destination-index refusal, got {other:?}"),
    }
}

/// XCII.309: the live x86 `madd` route no longer refuses at the positional
/// offset.  It still refuses (no close) and writes no output, but the next
/// named gap is later.  Skips cleanly when the `.bench` object is absent.
#[test]
fn the_live_x86_madd_route_moves_past_the_positional_offset_refusal() {
    let object = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(".bench/s2n-bignum/x86/generic/bignum_madd.o");
    if !object.is_file() {
        return;
    }
    let out = std::env::temp_dir().join(format!(
        "tekmerion-xcii309-xmadd-{}.tactic",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&out);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_emit_x86"))
        .args([
            "--task",
            "x86.bignum_madd.BIGNUM_MADD_CORRECT",
            "--mode",
            "answer",
            "--out",
        ])
        .arg(&out)
        .output()
        .expect("the emit_x86 binary runs");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !combined.contains("cannot express this positional offset safely")
            && !combined.contains("PositionalOffsetUnsupported"),
        "the live route must move past PositionalOffsetUnsupported: {combined}"
    );
    // T11.66.3: the blanket x86 refusal is gone, so the normal route now emits a
    // candidate.  It is a generated skeleton (the terminal conservation close is
    // still missing), but it is written and carries the corrected offsets.
    assert!(
        output.status.success(),
        "the live x86 madd route must emit its candidate: {combined}"
    );
    let answer = std::fs::read_to_string(&out).expect("the emitted x86 candidate was written");
    let _ = std::fs::remove_file(&out);
    // The decoded preamble is `entry 0xa -> head 0x1e` (seven steps) and the
    // statement declares the trimmed code span `0x8f` (143 bytes).
    assert!(answer.contains("X86_MK_CORE_EXEC_RULE"), "{answer}");
    assert!(answer.contains("(1--7)"), "{answer}");
    assert!(answer.contains("(s7:x86state)"), "{answer}");
    assert!(answer.contains("(word pc):int64,143"), "{answer}");
    assert!(!answer.contains("qword ptr ["), "{answer}");
    assert!(!answer.contains("@0"), "{answer}");
}

/// T11.26.1: an outer counter with no certified bound (a non-unit stride has no
/// decoded extent) is refused, never assigned a constant.
#[test]
fn an_outer_counter_without_a_certified_bound_is_refused() {
    let mut steps = madd_slice();
    for step in &mut steps {
        if step.mnemonic == "add"
            && step.operands.first().map(String::as_str) == Some("x9")
            && step.operands.get(1).map(String::as_str) == Some("x9")
        {
            // Advance the outer counter by two: not a monotone unit-stride
            // induction variable, so the decoded bound is not established.
            step.operands[2] = "#0x2".to_string();
        }
    }
    match OuterLoopContract::from_decoded(&steps, "arm", "x9", "x10", "P", "N") {
        Err(OuterCompositionRefusal::UncertifiedBound { counter, .. }) => {
            assert_eq!(counter, "x9");
        }
        other => panic!("expected an uncertified outer bound, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// T11.22 / T11.23.5 -- typed range analysis for the `madd` window bound
// ---------------------------------------------------------------------------

/// The exact base `B = 2^bits`.
fn power_of_two_test(bits: u32) -> ExactInt {
    let two = ExactInt::from_i64(2);
    let mut value = ExactInt::one();
    for _ in 0..bits {
        value = value.mul(&two);
    }
    value
}

/// The `madd`-shaped window obligation `A < B^3`, with the accumulator rule
/// `A_k <= A_0 + N*B^2`.  Returns the obligation, the two symbol ids, `B^2` and
/// `B^3`.
fn window_obligation(base_bits: u32) -> (RangeObligation, u64, u64, ExactInt, ExactInt) {
    let mut symbols = SymbolTable::new();
    let a0_id = symbols.declare("A_0");
    let n_id = symbols.declare("N");
    let base = power_of_two_test(base_bits);
    let b2 = base.mul(&base);
    let b3 = b2.mul(&base);
    let initial = RangeFact::bounded_above(Quantity::value("A"), RangeBound::Symbolic(a0_id));
    let product = RangeFact::bounded_above(Quantity::value("P"), RangeBound::Const(b2.clone()));
    let iterations = RangeFact::bounded_above(Quantity::value("N"), RangeBound::Symbolic(n_id));
    let obligation = RangeObligation::accumulator(
        Quantity::value("A"),
        3,
        Quantity::value("A"),
        Quantity::value("P"),
        Quantity::value("N"),
        vec![initial, product, iterations],
        symbols,
    );
    (obligation, a0_id, n_id, b2, b3)
}

// Every operand limb is `< B`, so its derived range fact has upper bound `B - 1`
// (and lower `0`), not `B`.
#[test]
fn a_limb_is_bounded_by_the_base() {
    let base = power_of_two_test(64);
    let fact = RangeFact::limb(Quantity::value("a"), 64);
    let ceiling = fact
        .upper
        .as_ref()
        .expect("a limb has an upper bound")
        .upper_value()
        .cloned();
    assert_eq!(ceiling, Some(base.sub(&ExactInt::one())));
    assert_eq!(fact.lower, Some(RangeBound::Const(ExactInt::zero())));
    assert!(
        base.sub(&ExactInt::one()) < base,
        "the upper bound is B-1, strictly below B"
    );
}

// `A_{k+1} = A_k + P_k` with `P_k <= P` gives `A_k <= A_0 + k*P`, so the derived
// window bound is exactly `A_0 + N*B^2` for the `madd` product.
#[test]
fn the_accumulator_bound_is_initial_plus_n_times_the_product_bound() {
    let (obligation, a0_id, n_id, b2, _b3) = window_obligation(64);
    let derived = obligation
        .derived_upper()
        .expect("the rule derives A_0 + N*P");
    let expected = SymbolicExpr::symbol(a0_id).add(&SymbolicExpr::symbol(n_id).scale(&b2));
    assert_eq!(derived, expected, "the bound is A_0 + N*B^2");

    let mut values = BTreeMap::new();
    values.insert(a0_id, ExactInt::from_i64(5));
    values.insert(n_id, ExactInt::from_i64(3));
    assert_eq!(
        derived.evaluate(&values),
        Some(ExactInt::from_i64(5).add(&ExactInt::from_i64(3).mul(&b2))),
        "concretely A_0 + N*B^2 with A_0 = 5, N = 3"
    );
}

// The sufficient condition for the top word not to overflow is
// `A_0 + N*B^2 < B^3`; the claim is exactly the `A < B^3` range proposition.
#[test]
fn the_window_overflow_condition_is_derived_from_the_bound() {
    let (obligation, a0_id, n_id, b2, b3) = window_obligation(64);
    let mut values = BTreeMap::new();
    values.insert(a0_id, ExactInt::zero());
    values.insert(n_id, ExactInt::from_i64(3));
    match obligation.replay(&values) {
        RangeReplay::Proved { residue } => {
            let derived = ExactInt::from_i64(3).mul(&b2);
            assert_eq!(residue, b3.sub(&ExactInt::one()).sub(&derived));
        }
        other => panic!("the window condition should hold under A_0 = 0, N = 3: {other:?}"),
    }
    let condition = obligation.condition();
    assert_eq!(condition.exponent, 3, "the claim is A < B^3");
    assert!(
        condition.is_well_formed_for(&tekmerion::tools::arith_derive::OverflowChannel::new(
            "q", 3
        )),
        "the claim states the top-word overflow channel"
    );
}

// A bound that does not clear the window is refuted, never silently proved.
#[test]
fn an_insufficient_bound_is_not_reported_as_proved() {
    let (obligation, a0_id, n_id, _b2, b3) = window_obligation(64);
    let mut values = BTreeMap::new();
    values.insert(a0_id, b3.sub(&ExactInt::one()));
    values.insert(n_id, ExactInt::one());
    match obligation.replay(&values) {
        RangeReplay::Refuted { shortfall } => {
            assert!(
                shortfall > ExactInt::zero(),
                "the derived bound exceeds the window by a positive amount"
            );
        }
        other => panic!("an insufficient bound must not be reported as proved: {other:?}"),
    }
}

// The replay recomputes the derivation in exact integers and returns the exact
// residue `(B^3 - 1) - (A_0 + N*B^2)`.
#[test]
fn the_range_certificate_replays_exactly() {
    let (obligation, a0_id, n_id, b2, b3) = window_obligation(64);
    let mut values = BTreeMap::new();
    values.insert(a0_id, ExactInt::from_i64(7));
    values.insert(n_id, ExactInt::from_i64(5));
    match obligation.replay(&values) {
        RangeReplay::Proved { residue } => {
            let derived = ExactInt::from_i64(7).add(&ExactInt::from_i64(5).mul(&b2));
            assert_eq!(residue, b3.sub(&ExactInt::one()).sub(&derived));
        }
        other => panic!("the certificate should replay to a proved claim: {other:?}"),
    }
}

// Applying the rule to the `madd` widths: `A_0 < B^3`, `N < B`, `P <= B^2` do
// not imply `A_0 + N*B^2 < B^3`.  The shortfall is `B^3 - B^2`, and the missing
// assumption is the top-carry-zero invariant, not the `m + n <= p` width bound.
#[test]
fn the_madd_window_is_not_provable_from_the_stated_widths() {
    let base = power_of_two_test(64);
    let b2 = base.mul(&base);
    let b3 = b2.mul(&base);
    let initial_upper = b3.sub(&ExactInt::one());
    let iterations_upper = base.sub(&ExactInt::one());
    let assessment = assess_window(&initial_upper, &iterations_upper, &b2, 3);
    println!("madd window: {}", assessment.sufficient_condition);
    println!("madd window: derived_max = {}", assessment.derived_max);
    println!("madd window: B^3 = {}", assessment.window);
    match assessment.verdict {
        WindowVerdict::RequiresAssumption {
            assumption,
            shortfall,
        } => {
            assert!(
                assumption.contains("top-carry-zero"),
                "the missing assumption is named: {assumption}"
            );
            assert_eq!(
                shortfall,
                b3.sub(&b2),
                "the loose bound exceeds B^3 - 1 by B^3 - B^2"
            );
        }
        other => panic!("the stated widths do not prove the window: {other:?}"),
    }
}

// The carry between `madd` outer passes is a *two-word* value (`V < B^2`), not the
// loose three-word `A_0 < B^3`; and a pass with `A < B^3` propagates
// `V = A div B < B^2`.  Both bounds are `B^2 - 1`.
#[test]
fn a_carried_value_is_bounded_by_its_word_count() {
    let base = power_of_two_test(64);
    let b2 = base.mul(&base);
    let expected = Some(b2.sub(&ExactInt::one()));

    let carried = RangeFact::carried_words(Quantity::value("V"), 64, 2);
    assert_eq!(
        carried
            .upper
            .as_ref()
            .and_then(|bound| bound.upper_value())
            .cloned(),
        expected
    );

    let propagated = RangeFact::propagated_carry(Quantity::value("A"), 64, 3);
    assert_eq!(
        propagated
            .upper
            .as_ref()
            .and_then(|bound| bound.upper_value())
            .cloned(),
        expected
    );
}

// With the *real* premises — carried value `< B^2`, input limb `< B`, product
// `< B^2`, diagonal length `<= (B - 1)/2` — the three-word window `A < B^3` is
// proved.  This is the correction to the loose `A_0 < B^3`, `N < B` premises.
#[test]
fn the_carried_madd_window_is_proved_from_the_real_premises() {
    let base = power_of_two_test(64);
    let b2 = base.mul(&base);
    let b3 = b2.mul(&base);
    let two = ExactInt::from_i64(2);
    let one = ExactInt::one();

    let half = power_of_two_test(63).sub(&one); // (B - 1)/2
    let expected = b2
        .sub(&one)
        .add(&base.sub(&one))
        .add(&half.mul(&b2.sub(&one)));
    // (B^2-1) + (B-1) + ((B-1)/2)*(B^2-1) = B^3/2 + B/2 - 1 = (B^3 + B - 2)/2.
    assert_eq!(expected.mul(&two), b3.add(&base).sub(&two));
    assert!(expected < b3, "the real premises keep A inside B^3");

    let obligation = RangeObligation::madd_carried_window(64);
    let derived = obligation
        .derived_upper()
        .expect("the carried-window premises are concrete")
        .constant_value()
        .clone();
    assert_eq!(derived, expected);

    match obligation.replay(&BTreeMap::new()) {
        RangeReplay::Proved { residue } => {
            assert_eq!(residue, b3.sub(&one).sub(&derived));
            assert!(residue > ExactInt::zero());
        }
        other => panic!("the real premises should prove the window: {other:?}"),
    }

    let assessment = WindowAssessment::carried_madd(64);
    assert_eq!(assessment.derived_max, expected);
    assert_eq!(assessment.window, b3);
    assert!(
        assessment.sufficient_condition.contains("propagated"),
        "the corrected model names the propagated carry: {}",
        assessment.sufficient_condition
    );
    assert!(matches!(assessment.verdict, WindowVerdict::Proved { .. }));

    // The loose premises are still not enough; the corrected bound is strictly
    // tighter, and only the corrected bound is proved.
    let loose = assess_window(&b3.sub(&one), &base.sub(&one), &b2, 3);
    assert!(assessment.derived_max < loose.derived_max);
    assert!(matches!(
        loose.verdict,
        WindowVerdict::RequiresAssumption { .. }
    ));
}

// The concrete instance `m = 1, n = 1, p = 2` with maximal limbs.  The exact
// result is `2*B^2 - 2*B = 1*B^2 + (B^2 - 2*B)`, so the written words are
// `z[0] = 0`, `z[1] = B - 2` and the returned carry is `1`; the propagated term
// reconstructs the exact result with no leftover.
#[test]
fn the_madd_returned_carry_propagates_the_exact_result() {
    let base = power_of_two_test(64);
    let b2 = base.mul(&base);
    let one = ExactInt::one();
    let two = ExactInt::from_i64(2);

    let a = base.sub(&one); // x[0] = B - 1
    let b = base.sub(&one); // y[0] = B - 1
    let z = base.sub(&one).add(&base.mul(&base.sub(&one))); // z[0] = z[1] = B - 1
    let result = a.mul(&b).add(&z);
    assert_eq!(result, b2.mul(&two).sub(&base.mul(&two))); // 2*B^2 - 2*B

    let low = b2.sub(&base.mul(&two)); // B^2 - 2*B
    let returned = one.clone(); // floor(result / B^2)
    assert_eq!(result, low.add(&b2.mul(&returned)));
    assert!(returned < base, "the returned carry is one word");

    // The written words are `0` and `B - 2`, and the lone inner pass has one
    // product, so its top word is zero; the returned `1` is the carry *above* the
    // two written words, not an inner overflow.
    assert_eq!(low, base.mul(&base.sub(&two)));
}

// A larger instance shows the inner accumulator's top word `c` is *not* always
// zero: with `m = n = 2`, `p = 4` and maximal limbs it reaches `1` on the
// two-product diagonals, and it is exactly the propagated carry `V = A div B`.
#[test]
fn the_madd_top_word_can_be_nonzero_and_is_propagated() {
    let base = power_of_two_test(64);
    let b2 = base.mul(&base);
    let one = ExactInt::one();
    let two = ExactInt::from_i64(2);
    let limb = base.sub(&one);
    let product = limb.mul(&limb); // (B - 1)^2

    // `V_{k-1}` before each pass (`V_{-1}=0`), computed from the recurrence:
    // 0, B-1, 2B-2, B, 1.
    let carried = [
        ExactInt::zero(),
        base.sub(&one),
        base.sub(&one).mul(&two),
        base.clone(),
        one.clone(),
    ];
    // Diagonal products for maximal limbs: P_0 = P, P_1 = 2P, P_2 = P, P_3 = 0.
    let diagonal = [
        product.clone(),
        product.mul(&two),
        product.clone(),
        ExactInt::zero(),
    ];

    let mut saw_nonzero_top_word = false;
    for k in 0..4 {
        let accumulator = carried[k].add(&limb).add(&diagonal[k]); // V_{k-1} + z_k + P_k
        if k == 1 || k == 2 {
            // One full `B^2` in the accumulator means the top word is 1.
            assert!(accumulator >= b2 && accumulator < b2.mul(&two));
            saw_nonzero_top_word = true;
        }
        // The next carried value is `A div B`; it is two words, and the
        // reconstruction `A = V_k*B + (A mod B)` holds with the known low word
        // (`0, 0, B-2, B-1` for `k = 0, 1, 2, 3`).
        let low_word = match k {
            0 | 1 => ExactInt::zero(),
            2 => base.sub(&two),
            _ => base.sub(&one),
        };
        assert_eq!(
            accumulator,
            carried[k + 1].mul(&base).add(&low_word),
            "the pass propagates V = A div B and writes A mod B"
        );
        assert!(carried[k + 1] < b2, "the carried value stays two words");
    }
    assert!(saw_nonzero_top_word, "the top word is not always zero");
}

// The replay is a consistency check, not a proof.  Only a kernel-checked verdict
// discharges the obligation, and only for exactly its canonical proposition.
#[test]
fn the_range_replay_is_not_a_witness_but_a_checked_verdict_is() {
    let (obligation, a0_id, n_id, _b2, _b3) = window_obligation(64);
    let mut values = BTreeMap::new();
    values.insert(a0_id, ExactInt::zero());
    values.insert(n_id, ExactInt::from_i64(3));
    assert!(
        obligation.replay(&values).is_proved(),
        "the arithmetic replay succeeds"
    );

    let bound = LoopBound::from_decoded(&decoded_inner_loop(), "arm", "X13", "N")
        .expect("the decoded counter bounds the loop");
    let context = SemanticContextId::of_bound(64, &bound, &ProgramIdentity::unknown());
    let range = obligation.condition();
    let verdict = range_verdict(&range, &context);
    let discharge = obligation
        .discharge(&verdict, context.clone())
        .expect("a checked verdict discharges the condition");
    assert_eq!(discharge.proposition(), &range.proposition_digest());
    assert_eq!(discharge.context(), &context);

    let other = RangeCondition {
        lhs: range.lhs.clone(),
        exponent: range.exponent + 1,
    };
    let unrelated = range_verdict(&other, &context);
    assert!(matches!(
        obligation.discharge(&unrelated, context),
        Err(ObligationRefusal::PropositionMismatch { .. })
    ));
}

// ---------------------------------------------------------------------------
// T11.26.1 / XCII.138 -- the decoded diagonal extent and the propagated carry
// ---------------------------------------------------------------------------

// The inner extent is `N_k = min(k+1,m) - max(0,k+1-n)`, decoded from the
// `csel` start/stop indices.  Its maximum over the passes is `min(m, n)`, and
// `m + n <= p` gives `min(m, n) <= (m + n)/2`; this is the premise the range
// rule consumes, not the loose `N < B`.
#[test]
fn the_decoded_diagonal_extent_is_bounded_by_min_m_n() {
    for (m, n, p) in [(1u64, 1u64, 2u64), (2, 3, 5), (4, 4, 8), (6, 2, 8)] {
        let extent = DiagonalExtent::new(m, n);
        assert_eq!(extent.bound(), m.min(n));
        assert_eq!(
            extent.widest(p),
            m.min(n),
            "the widest diagonal over the {p} passes is min(m,n) for m={m}, n={n}"
        );
        assert!(extent.fits(p), "m + n <= p");
        assert!(
            extent.respects_bound(p),
            "N_k <= min(m,n) <= (m+n)/2 for m={m}, n={n}, p={p}"
        );
        // The decoded start/stop reproduce the diagonal: a pair (i, j) has
        // i + j = k, i < m, j < n, and the count is stop - start.
        for k in 0..p {
            let start = extent.start(k);
            let stop = extent.stop(k);
            let count = (0..m)
                .filter(|&i| {
                    let j = k as i128 - i as i128;
                    j >= 0 && (j as u64) < n
                })
                .count() as u64;
            assert_eq!(stop.saturating_sub(start), count, "diagonal k={k}");
            assert!(count <= m.min(n));
        }
    }
}

// Threading the concrete extent into the range rule gives the same `A < B^3`
// conclusion with the tighter `N <= min(m,n)` premise (not `(B-1)/2`), and the
// derivation replays as proved.
#[test]
fn the_madd_decoded_window_threads_the_real_extent() {
    let base = power_of_two_test(64);
    let one = ExactInt::one();
    let b2 = base.mul(&base);
    let b3 = b2.mul(&base);

    let (m, n, p) = (2u64, 3u64, 5u64);
    let extent = DiagonalExtent::new(m, n);
    let obligation = RangeObligation::madd_decoded_window(64, extent, p)
        .expect("the decoded extent fits the result width");
    let derived = obligation
        .derived_upper()
        .expect("the decoded-window premises are concrete")
        .constant_value()
        .clone();
    // (B^2-1) + (B-1) + min(m,n)*(B^2-1) with min(2,3) = 2.
    let expected = b2
        .sub(&one)
        .add(&base.sub(&one))
        .add(&ExactInt::from_i64(2).mul(&b2.sub(&one)));
    assert_eq!(derived, expected);
    assert!(derived < b3);
    assert!(matches!(
        obligation.replay(&BTreeMap::new()),
        RangeReplay::Proved { .. }
    ));

    // The uniform (worst-case) premise is strictly looser, and still proved.
    let uniform = RangeObligation::madd_carried_window(64);
    let uniform_derived = uniform
        .derived_upper()
        .expect("the uniform premises are concrete")
        .constant_value()
        .clone();
    assert!(derived < uniform_derived, "the decoded extent is tighter");
    assert!(matches!(
        uniform.replay(&BTreeMap::new()),
        RangeReplay::Proved { .. }
    ));
}

// A decoded extent that does not fit the result width (`m + n > p`) is refused:
// the routine intentionally ignores the high diagonals, so the window argument
// does not apply.
#[test]
fn an_extent_wider_than_the_result_is_refused() {
    let extent = DiagonalExtent::new(3, 3);
    assert!(!extent.fits(5));
    assert!(matches!(
        RangeObligation::madd_decoded_window(64, extent, 5),
        Err(
            tekmerion::tools::arith_derive::RangeRefusal::ExtentExceedsWidth {
                left: 3,
                right: 3,
                passes: 5,
            }
        )
    ));
    assert!(matches!(
        terminal_carry_max(extent, 5, 64),
        Err(tekmerion::tools::arith_derive::RangeRefusal::ExtentExceedsWidth { .. })
    ));
}

// The terminal propagated carry `V_{p-1} = floor(R/B^p)` is 0 or 1 under
// `m + n <= p`, so the returned word is the whole carry; it is at most one and
// therefore fits a single base-`B` limb.
#[test]
fn the_terminal_carry_is_binary_under_the_width_guard() {
    let base = power_of_two_test(64);
    let one = ExactInt::one();
    for (m, n, p) in [(1u64, 1u64, 2u64), (2, 2, 4), (2, 3, 5), (0, 1, 2)] {
        let value = terminal_carry_max(DiagonalExtent::new(m, n), p, 64)
            .expect("the extent fits the result width");
        assert!(
            value <= one,
            "V_{{p-1}} in {{0,1}} for m={m}, n={n}, p={p}: got {value}"
        );
        assert!(value < base, "the returned carry is one word");
    }
    // The maximal `m = n = 1, p = 2` instance does return `1`.
    assert_eq!(
        terminal_carry_max(DiagonalExtent::new(1, 1), 2, 64).unwrap(),
        one
    );
}

// The composed relation identifies the propagated carry `V_k = c*B + h`: the
// carried pair at the outer back edge is (`x6`, `x7`) with `x8` promoted into
// `x7`, so `V = 2 EXP 64*x7 + x6`, and the weighted relation carries
// `B^P * V_{p-1}` as its endpoint.  This is the accumulated relation
// `sum_t z'[t] B^t + B^P V_{p-1} = sum_t z[t] B^t + sum_{i,j} x_i y_j B^{i+j}`.
#[test]
fn the_composed_relation_carries_the_propagated_top_word() {
    let steps = madd_slice();
    let (summation, contract, _inner) = madd_inner_summary(&steps);
    let outer = compose_outer(&summation, &contract)
        .expect("the inner summary composes into the outer loop");

    let carry = outer
        .propagated_carry()
        .expect("the composed relation records the promoted top word");
    assert_eq!(carry.low, "x6");
    assert_eq!(carry.high, "x7");
    assert_eq!(carry.top, "x8");
    assert_eq!(carry.render(), "2 EXP 64*x7 + x6");

    let rendered = outer.render_relation(Base::Symbol);
    // The carried endpoint is `B^P*(x6@P + B*x7@P) = B^P*V_{p-1}`.
    assert!(
        rendered.contains("2 EXP (64 * P) * x6@P") && rendered.contains("B*2 EXP (64 * P) * x7@P"),
        "the propagated carry is the weighted endpoint: {rendered}"
    );
    // The destination memory sums on both sides give the low digits.
    assert!(
        rendered.contains("x1[x9]'") && rendered.contains("x1[x9]"),
        "the written and original destination arrays both appear: {rendered}"
    );
    // The inner product sum is weighted by `B^(i+j)`, not a fixed order.
    assert!(
        rendered.contains(
            "nsum {x9 | x9 < P} (\\x9. 2 EXP (64 * x9) * nsum {k | k < N} (\\k. (x11 k * x12 k))"
        ),
        "each diagonal product is weighted by B^k: {rendered}"
    );
}

// ---------------------------------------------------------------------------
// XCII.139 -- the shared memory-summed positional relation emitter
// ---------------------------------------------------------------------------

/// The typed positional relation for the decoded `madd` outer composition, with
/// the entry boundary marked zero from the decoded preamble.
fn madd_positional_relation() -> (PositionalRelation, Vec<Step>) {
    let steps = madd_slice();
    let (summation, contract, _inner) = madd_inner_summary(&steps);
    let outer = compose_outer(&summation, &contract)
        .expect("the inner summary composes into the outer loop");
    let relation =
        PositionalRelation::from_outer(&outer).expect("the composed relation is positional");
    let words = relation.entry_words();
    assert!(
        entry_words_zeroed(&steps, &words),
        "the decoded preamble zeroes the entry words {words:?}"
    );
    (
        relation.with_zero_entry(true).with_destination_name("z"),
        steps,
    )
}

/// The emitter renders the invariant and its obligations from the typed terms.
/// Mutating a typed summand changes the rendered text, so the output is not a
/// string template keyed on the routine.
#[test]
fn the_positional_relation_renders_from_typed_terms() {
    let (relation, _steps) = madd_positional_relation();
    let rendered = render_positional_relation(&relation);

    assert!(
        rendered.contains("invariant:"),
        "the emission names the invariant: {rendered}"
    );
    assert!(
        rendered.contains("induction:"),
        "the emission names the induction obligation: {rendered}"
    );
    assert!(
        rendered.contains("exit:"),
        "the emission names the exit obligation: {rendered}"
    );
    assert!(
        rendered.contains("bignum_from_memory(z,P)"),
        "the exit uses the statement's destination name: {rendered}"
    );

    // The exact normal form: the carried endpoint, the destination sum, the
    // source sum and the weighted diagonal contribution.
    assert_eq!(
        relation.invariant(Base::Exp64),
        "2 EXP (64 * P) * (2 EXP 64*x7@P + x6@P) \
         + nsum {x9 | x9 < P} (\\x9. 2 EXP (64 * x9) * x1[x9]') \
         = nsum {x9 | x9 < P} (\\x9. 2 EXP (64 * x9) * x1[x9]) \
         + nsum {x9 | x9 < P} (\\x9. 2 EXP (64 * x9) * nsum {k | k < N} (\\k. (x11 k * x12 k)))",
        "the invariant is the typed relation in positional normal form"
    );

    // Change a typed summand and the rendered text must follow.  This is what
    // distinguishes an emitter over `PositionalSum` from a fixed template.
    let mut mutated = relation.clone();
    if let ValueTerm::MemoryElement { array, .. } = &mut mutated.destination[0].body {
        *array = "q7".to_string();
    } else {
        panic!("the destination summand is a typed memory element");
    }
    let mutated_text = mutated.invariant(Base::Exp64);
    assert!(
        mutated_text.contains("q7[x9]'"),
        "the mutated destination array is rendered: {mutated_text}"
    );
    assert!(
        !mutated_text.contains("x1[x9]'"),
        "the original destination array is gone: {mutated_text}"
    );
}

/// The carried endpoint is `B^P * (x6@P + B*x7@P)`, and the promoted top word
/// `x8` is recorded as the exit obligation's high word.
#[test]
fn the_relation_covers_the_carried_top_word() {
    let (relation, _steps) = madd_positional_relation();
    let carried = relation
        .carried
        .as_ref()
        .expect("the two-loop shape identifies the carried endpoint");
    assert_eq!(carried.bound, "P");
    assert_eq!(carried.top.as_deref(), Some("x8"));
    assert_eq!(
        carried.value(Base::Exp64),
        "2 EXP 64*x7@P + x6@P",
        "the carried value is the promoted pair"
    );
    assert_eq!(
        carried.render(Base::Exp64),
        "2 EXP (64 * P) * (2 EXP 64*x7@P + x6@P)"
    );

    let rendered = render_positional_relation(&relation);
    assert!(
        rendered.contains("2 EXP (64 * P) * (2 EXP 64*x7@P + x6@P)"),
        "the invariant carries the top word: {rendered}"
    );
    assert!(
        rendered.contains("promoted top word: x8"),
        "the exit names the promoted top word: {rendered}"
    );
}

/// A coefficient that is not a monomial `±B^k` cannot be a positional weight.
#[test]
fn the_general_shape_rejects_a_non_positional_weight() {
    let body = ValueTerm::MemoryElement {
        array: "z".to_string(),
        index: IndexVar::new("t"),
        fresh: true,
    };
    match PositionalSum::new(
        PositionalRole::Destination,
        body.clone(),
        "t",
        "P",
        BasePoly::constant(2),
    ) {
        Err(PositionalRefusal::NonPositionalWeight { coefficient, .. }) => {
            assert_eq!(coefficient, "2", "the offending weight is reported");
        }
        other => panic!("a constant weight of 2 is not positional: {other:?}"),
    }
    // `B + 1` is a sum of degrees, not a monomial either.
    assert!(matches!(
        PositionalSum::new(
            PositionalRole::Contribution,
            body,
            "t",
            "P",
            BasePoly::from_coeffs(vec![1, 1]),
        ),
        Err(PositionalRefusal::NonPositionalWeight { .. })
    ));
    // `B` itself is positional.
    assert!(PositionalSum::new(
        PositionalRole::Source,
        ValueTerm::Name("z@0".to_string()),
        "t",
        "P",
        BasePoly::base_pow(1),
    )
    .is_ok());
}

/// The `madd` route goes through the one shared emitter; no target-specific
/// proof body or named close was added to `emit.rs`.
#[test]
fn the_emit_path_uses_the_shared_close() {
    let source = include_str!("../src/tools/emit.rs");
    let arm_start = source
        .find("VarArith::Madd => {")
        .expect("the emitter has a madd arm");
    let builds = source
        .find("PositionalRelation::from_outer")
        .expect("the madd arm builds the shared typed relation");
    let renders = source
        .find("render_positional_relation(")
        .expect("the madd arm renders through the shared emitter");
    assert!(
        arm_start < builds && builds < renders,
        "the shared relation and renderer are used inside the madd arm"
    );
    // One renderer call in the whole emitter: no second proof body.
    assert_eq!(
        source.matches("render_positional_relation(").count(),
        1,
        "there is exactly one positional-relation renderer call"
    );
    // No target-specific close: no routine name, no per-target function.
    assert!(
        !source.contains("BIGNUM_MADD"),
        "the emitter names no madd task"
    );
    assert!(
        !source.contains("fn madd_"),
        "the emitter has no madd-specific close function"
    );
}

/// T11.77.26: the accumulator window is ordered by the decoded transport's
/// significance (low/middle/high), not by the role map's register-token order.
///
/// Variant A renames `c`/`h`/`l` so the token order `r11 < r12 < r14` is *not*
/// the significance order; the transport derives `l = R12`, `h = R11`,
/// `c = R14`.  Before T11.77.26 the emit path used the token order and
/// nominated the store-value word (`R12`) where the first shift word (`R11`) is
/// required, so the post-store conservation guard fired.
#[test]
fn a_renamed_accumulator_is_ordered_by_the_decoded_transport() {
    use tekmerion::tools::arith_derive::PassTransport;
    use tekmerion::tools::emit::accumulator_significance_order;

    let transport = PassTransport {
        // low = store value (l), mid = first shift (h), high = second shift (c).
        accumulator: ["R12".to_string(), "R11".to_string(), "R14".to_string()],
        store_value: "R12".to_string(),
        shift_words: ["R11".to_string(), "R14".to_string()],
        product: ["RAX".to_string(), "RDX".to_string()],
        counter: "RBP".to_string(),
        store_index: 35,
    };
    // The role map's `BTreeMap` iteration order over tokens r11 < r12 < r14.
    let token_order = ["R11".to_string(), "R12".to_string(), "R14".to_string()];

    let ordered = accumulator_significance_order(&token_order, Some(&transport));
    assert_eq!(
        ordered,
        ["R12".to_string(), "R11".to_string(), "R14".to_string()],
        "significance order follows the transport, not the token order"
    );
    // The nominated stability/keep registers are the middle and high words --
    // exactly the two shift words -- never the store value.
    let stability: Vec<&String> = ordered.iter().skip(1).collect();
    assert_eq!(
        stability,
        vec![&transport.shift_words[0], &transport.shift_words[1]]
    );
    assert!(!stability.contains(&&transport.store_value));
}

/// The transport-derived order is the token order for the reference routine and
/// the carry-preserving sibling, so their emitted answers stay identical; with
/// no transport the token order is the retained fallback.
#[test]
fn a_reference_order_is_unchanged_by_the_transport() {
    use tekmerion::tools::arith_derive::PassTransport;
    use tekmerion::tools::emit::accumulator_significance_order;

    let transport = PassTransport {
        accumulator: ["R13".to_string(), "R14".to_string(), "R15".to_string()],
        store_value: "R13".to_string(),
        shift_words: ["R14".to_string(), "R15".to_string()],
        product: ["RAX".to_string(), "RDX".to_string()],
        counter: "RBX".to_string(),
        store_index: 6,
    };
    let token_order = ["R13".to_string(), "R14".to_string(), "R15".to_string()];
    assert_eq!(
        accumulator_significance_order(&token_order, Some(&transport)),
        token_order,
        "the reference routine's order is unchanged"
    );
    assert_eq!(
        accumulator_significance_order(&token_order, None),
        token_order,
        "the no-transport fallback keeps the token order"
    );
}

/// T11.77.27: the inner invariant presents the accumulator window in
/// significance order (`low + B*mid + B^2*high`), not in the role map's
/// register-token order.
///
/// A renamed accumulator triple (`l = R12`, `h = R11`, `c = R14`) makes the
/// token order `R11 < R12 < R14`; before this fix the renderer emitted
/// `B*mid + low + B^2*high`.  The transport lemma and the exit conservation
/// consume the window as `low + B*mid + B^2*high`, so that candidate failed the
/// post-store conservation close (`EXIT_CONSERVATION_UNCLOSED`) and then the
/// closing tactic raised `Failure("hd")`.  The exit-stability cuts it emits must
/// still name the decoded first-write (post-store) states `s2`/`s3`.
///
/// The regression is exercised on the real variant-A object when the
/// (git-ignored) `.bench` inputs are present, and the reference object's answer
/// is checked alongside to prove its order is unchanged.  On the pre-fix
/// emitter the significance-order assertion fails; it skips cleanly when the
/// bench inputs are absent.
#[test]
fn a_renamed_accumulator_invariant_is_in_significance_order() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let variant = root.join(".bench/s2n-bignum/x86/generic/bignum_madd_variant.o");
    let reference = root.join(".bench/s2n-bignum/x86/generic/bignum_madd.o");
    let query = root.join(".bench/xcii339/x86madd/query.txt");
    if !variant.is_file() || !reference.is_file() || !query.is_file() {
        return;
    }
    let emit = |object: &std::path::Path, name: &str| -> String {
        let out = std::env::temp_dir().join(format!(
            "tekmerion-xcii460-t117727-{}-{}.answer",
            name,
            std::process::id()
        ));
        let _ = std::fs::remove_file(&out);
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_emit_x86"))
            .arg("--object")
            .arg(object)
            .arg("--query")
            .arg(&query)
            .args([
                "--theorem",
                "BIGNUM_MADD_CORRECT",
                "--op",
                "madd",
                "--mode",
                "answer",
                "--out",
            ])
            .arg(&out)
            .output()
            .expect("the emit_x86 binary runs");
        assert!(
            output.status.success(),
            "the emitter writes the answer: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let answer = std::fs::read_to_string(&out).expect("the answer was written");
        let _ = std::fs::remove_file(&out);
        answer
    };

    let variant_answer = emit(&variant, "variant-a");
    // Significance order: low (`R12`), then `B*mid` (`R11`), then `B^2*high`
    // (`R14`).  The token order `R11 < R12 < R14` must not leak in.
    assert!(
        variant_answer.contains(
            "val (read R12 s) + 2 EXP 64*val (read R11 s) + 2 EXP (2 * 64)*val (read R14 s)"
        ),
        "the renamed accumulator window is in significance order"
    );
    assert!(
        !variant_answer.contains(
            "2 EXP 64*val (read R11 s) + val (read R12 s) + 2 EXP (2 * 64)*val (read R14 s)"
        ),
        "the middle word must not precede the low word in the window"
    );
    // The exit-stability cuts still name the decoded first-write (post-store)
    // states: `h` (`R11`) is first written by the first `adc` at `s2`, `c`
    // (`R14`) by the second `adc` at `s3`.
    assert!(
        variant_answer.contains("read R11 s2 = read R11 s1")
            && variant_answer.contains("read R14 s3 = read R14 s1"),
        "the stability cuts name the post-store first-write states"
    );

    // The reference routine's significance order is unchanged.
    let reference_answer = emit(&reference, "reference");
    assert!(
        reference_answer.contains(
            "val (read R13 s) + 2 EXP 64*val (read R14 s) + 2 EXP (2 * 64)*val (read R15 s)"
        ),
        "the reference accumulator window is unchanged"
    );
}

/// The decoded loop geometry for the `madd` kernel steps.  The operand lengths
/// and the offsets are the decoded plan's; the test fixes them so the rendered
/// text can be read, and mutating a field must change the emission.
fn madd_kernel_plan() -> KernelPlan {
    KernelPlan {
        exec: "BIGNUM_MADD_EXEC".to_string(),
        state: "s".to_string(),
        outer_index: "k".to_string(),
        body_index: "i".to_string(),
        outer_extent: "p".to_string(),
        outer_head: "pc + 0x10".to_string(),
        outer_test: "pc + 0x84".to_string(),
        inner_head: "pc + 0x50".to_string(),
        inner_test: "pc + 0x70".to_string(),
        result: "z".to_string(),
        operand_a: "a".to_string(),
        operand_b: "b".to_string(),
        operand_c: "c".to_string(),
        len_m: "m".to_string(),
        len_n: "n".to_string(),
        len_p: "p".to_string(),
    }
}

/// XCII.140: the inner accumulator recursion is emitted as a setup loop tactic
/// over the *decoded* diagonal `b - a = min(k+1,m) - max(0,k+1-n)`, not a
/// constant, and the rendered extent follows the decoded operand lengths.
#[test]
fn the_inner_recursion_uses_the_decoded_diagonal() {
    let (relation, _steps) = madd_positional_relation();
    let plan = madd_kernel_plan();
    assert_eq!(
        plan.diagonal_extent(),
        "(MIN (k + 1) m) - ((k + 1) - n)",
        "the extent is the decoded diagonal b - a"
    );
    let text = relation
        .inner_recursion(&plan)
        .expect("the inner recursion is emitted");
    assert!(
        text.contains("ENSURES_WHILE_P"),
        "the setup's partial-range loop tactic is named: {text}"
    );
    assert!(
        text.contains("b - a = (MIN (k + 1) m) - ((k + 1) - n)"),
        "the extent is the decoded diagonal, not a constant: {text}"
    );
    assert!(
        text.contains("pc + 0x50") && text.contains("pc + 0x70"),
        "the decoded inner head and test are used: {text}"
    );
    assert!(
        !text.contains("<start>") && !text.contains("<stop>"),
        "no placeholder remains: {text}"
    );
    // The extent is derived from the statement: renaming the right operand
    // changes it, so it cannot be a fixed string.
    let mut renamed = plan.clone();
    renamed.len_n = "n2".to_string();
    let renamed_text = relation.inner_recursion(&renamed).unwrap();
    assert_ne!(text, renamed_text, "the extent tracks the typed operand");
    assert!(renamed_text.contains("((k + 1) - n2)"));
    // Without a recorded inner loop there is no recursion to emit.
    let mut no_inner = relation.clone();
    no_inner.inner = None;
    assert_eq!(
        no_inner.inner_recursion(&plan),
        Err(PositionalRefusal::NoInner)
    );
}

/// XCII.140: the terminal bridge names the exact goal shape and the genuine
/// setup lemmas (`BIGDIGITSUM_WORKS` upstream in `common/bignum.ml`, and the
/// core `NSUM_NSUM_PRODUCT` / `NSUM_SUPERSET`), and follows the parsed operands.
#[test]
fn the_terminal_bridge_names_the_genuine_lemmas_and_goal() {
    let (relation, _steps) = madd_positional_relation();
    let plan = madd_kernel_plan();
    let text = relation.terminal_bridge(&plan);
    assert!(
        text.contains("bignum_from_memory(z,val p) = lowdigits (a * b + c) (val p)"),
        "the bridge states the exact exit goal: {text}"
    );
    for lemma in [
        "BIGDIGITSUM_WORKS",
        "NSUM_NSUM_PRODUCT",
        "NSUM_SUPERSET",
        "BIGNUM_FROM_MEMORY_EQ_LOWDIGITS",
    ] {
        assert!(text.contains(lemma), "the bridge cites {lemma}: {text}");
    }
    // General over the parsed operands.
    let mut renamed = plan.clone();
    renamed.operand_a = "u".to_string();
    let renamed_text = relation.terminal_bridge(&renamed);
    assert_ne!(text, renamed_text);
    assert!(renamed_text.contains("lowdigits (u * b + c)"));
}

/// Both kernel steps are emitted together from the same typed relation.
#[test]
fn the_kernel_steps_are_both_emitted() {
    let (relation, _steps) = madd_positional_relation();
    let plan = madd_kernel_plan();
    let text = render_kernel_steps(&relation, &plan);
    assert!(text.contains("inner recursion:"), "{text}");
    assert!(text.contains("terminal bridge:"), "{text}");
    assert!(text.contains("ENSURES_WHILE_P"), "{text}");
    assert!(text.contains("NSUM_NSUM_PRODUCT"), "{text}");
}

// ---------------------------------------------------------------------------
// XCII.146 -- the lowering of the typed invariant into the HOL state
// ---------------------------------------------------------------------------

/// The role map the `madd` decode supplies: the destination and the two operand
/// arrays, the carried pair and its promoted top word, the outer counter, and
/// the two inner product-load registers.  Nothing here is routine-specific; the
/// lowering reads only these roles.
fn madd_role_map() -> StateRoleMap {
    StateRoleMap::new("s", "s0")
        .with_rename("P", "p")
        .with_array(
            "x1",
            ArrayRole::limb("x1", "word z")
                .with_count("p")
                .with_original("c"),
        )
        .with_array(
            "x3",
            ArrayRole::limb("x3", "word x")
                .with_count("m")
                .with_source_value("a"),
        )
        .with_array(
            "x5",
            ArrayRole::limb("x5", "word y")
                .with_count("n")
                .with_source_value("b"),
        )
        .with_register(
            "x0",
            RegisterRole::Bound {
                register: "X0".to_string(),
                value: "word p".to_string(),
            },
        )
        .with_register(
            "x2",
            RegisterRole::Bound {
                register: "X2".to_string(),
                value: "word m".to_string(),
            },
        )
        .with_register(
            "x4",
            RegisterRole::Bound {
                register: "X4".to_string(),
                value: "word n".to_string(),
            },
        )
        .with_register(
            "x9",
            RegisterRole::Counter {
                register: "X9".to_string(),
            },
        )
        .with_register(
            "x6",
            RegisterRole::Word {
                register: "X6".to_string(),
            },
        )
        .with_register(
            "x7",
            RegisterRole::Word {
                register: "X7".to_string(),
            },
        )
        .with_register(
            "x8",
            RegisterRole::Word {
                register: "X8".to_string(),
            },
        )
        .with_register(
            "x11",
            RegisterRole::Limb {
                register: "X11".to_string(),
                array: "x3".to_string(),
                index: Some(IndexExpr::Binder),
            },
        )
        .with_register(
            "x12",
            RegisterRole::Limb {
                register: "X12".to_string(),
                array: "x5".to_string(),
                index: Some(IndexExpr::Sub(
                    Box::new(IndexExpr::Register("x9".to_string())),
                    Box::new(IndexExpr::Binder),
                )),
            },
        )
}

/// The lowering maps a versioned register to a readable state expression at the
/// right point, and a memory sum whose binder is its own index to `bignum`.
#[test]
fn the_lowering_maps_registers_and_memory_to_state() {
    let (relation, _steps) = madd_positional_relation();
    let roles = madd_role_map();

    assert_eq!(
        roles.lower_name("x6@P", ProgramPoint::Current),
        "val (read X6 s)"
    );
    assert_eq!(
        roles.lower_name("x6@0", ProgramPoint::Entry),
        "val (read X6 s0)"
    );
    // A captured value is used for the overwritten source at the current point.
    assert_eq!(roles.lower_name("c", ProgramPoint::Current), "c");

    let destination = &relation.destination[0];
    assert_eq!(
        roles
            .lower_positional_sum(destination, ProgramPoint::Current)
            .unwrap(),
        "bignum_from_memory(word z,p) s",
        "the destination sum is the current array value"
    );
    let source = &relation.source[0];
    assert_eq!(
        roles
            .lower_positional_sum(source, ProgramPoint::Current)
            .unwrap(),
        "c",
        "the overwritten source is the captured original"
    );
    let contribution = &relation.contributions[0];
    let lowered = roles
        .lower_positional_sum(contribution, ProgramPoint::Current)
        .unwrap();
    assert!(
        lowered.contains("nsum {")
            && lowered.contains("memory :> bytes64")
            && lowered.contains("word_add (word x)")
            && lowered.contains("word_add (word y)"),
        "the inner product loads become memory reads: {lowered}"
    );
}

/// The lowering is over the typed shape, not the routine: a single-loop product
/// (`mul`/`sqr`/`cmul`) lowers with the same rules, and changing a role changes
/// the text.
#[test]
fn the_lowering_is_general_over_a_single_loop_product() {
    let index = IndexVar::new("t");
    let destination = PositionalSum::new(
        PositionalRole::Destination,
        ValueTerm::MemoryElement {
            array: "x2".to_string(),
            index: index.clone(),
            fresh: true,
        },
        "t",
        "k",
        BasePoly::constant(1),
    )
    .unwrap();
    let source = PositionalSum::new(
        PositionalRole::Source,
        ValueTerm::MemoryElement {
            array: "x2".to_string(),
            index: index.clone(),
            fresh: false,
        },
        "t",
        "k",
        BasePoly::constant(1),
    )
    .unwrap();
    let product_body = IndexedExpr::new(
        index.clone(),
        Expr::Mul(Box::new(Expr::var("x4")), Box::new(Expr::var("x5"))),
    );
    let contribution = PositionalSum::new(
        PositionalRole::Contribution,
        ValueTerm::WeightedPartialSum {
            body: Box::new(product_body),
            bound: "k".to_string(),
        },
        "t",
        "k",
        BasePoly::constant(1),
    )
    .unwrap();
    let relation = PositionalRelation::new(
        vec![destination],
        vec![source],
        vec![contribution],
        None,
        None,
        LoopBound {
            counter: "X0".to_string(),
            direction: BoundDirection::Up,
            extent: "k".to_string(),
            region_blocks: 1,
            update_offset: 0,
        },
        None,
        None,
        None,
        "z",
    )
    .unwrap();
    let roles = StateRoleMap::new("s", "s0")
        .with_array("x2", ArrayRole::limb("x2", "word z"))
        .with_register(
            "x4",
            RegisterRole::Word {
                register: "X4".to_string(),
            },
        )
        .with_register(
            "x5",
            RegisterRole::Word {
                register: "X5".to_string(),
            },
        );
    let invariant = roles.lower_invariant(&relation).unwrap();
    assert!(
        invariant.contains("bignum_from_memory(word z,k) s")
            && invariant.contains("nsum {")
            && invariant.contains("val (read X4 s)")
            && invariant.contains("val (read X5 s)"),
        "the single-loop product lowers generically: {invariant}"
    );
    // A different pointer changes the lowered text, so it is not a template.
    let renamed = StateRoleMap::new("s", "s0")
        .with_array("x2", ArrayRole::limb("x2", "word q"))
        .with_register(
            "x4",
            RegisterRole::Word {
                register: "X4".to_string(),
            },
        )
        .with_register(
            "x5",
            RegisterRole::Word {
                register: "X5".to_string(),
            },
        );
    assert_ne!(renamed.lower_invariant(&relation).unwrap(), invariant);
}

/// The invariant carries the overwritten destination's entry value bound: the
/// addend `c = bignum_from_memory(cptr,p)` is a `p`-word bignum, so `c < B^p`.
/// Deriving it from the array role's captured `original` and declared `count`
/// (not from a routine literal) is what lets the terminal carry apply
/// `CARRY_TERM` at the exit, where the entry equation is no longer available.
#[test]
fn the_invariant_carries_the_addend_bound_from_the_limb_structure() {
    let (relation, _steps) = madd_positional_relation();
    let roles = madd_role_map();

    // The destination role records both `original = c` and `count = p`, so it is
    // the only addend source (the operand arrays are read-only, no `original`).
    assert_eq!(
        roles.addend_bounds(),
        vec![("c".to_string(), "p".to_string())],
        "only the overwritten destination contributes an addend bound"
    );
    assert_eq!(roles.lower_addend_bound("c", "p"), "c < 2 EXP (64 * p)");

    // The loop invariant carries the bound as a conjunct, at the loop counter.
    let invariant = relation.outer_invariant(&roles, "k").unwrap();
    assert!(
        invariant.contains("c < 2 EXP (64 * p)"),
        "the addend bound is an invariant conjunct: {invariant}"
    );
    // It is the declared length `p`, not the counter `k` or the pass variable.
    assert!(!invariant.contains("c < 2 EXP (64 * k)"), "{invariant}");

    // The initial obligation derives the bound from the specification's entry
    // equation via BIGNUM_FROM_MEMORY_BOUND, not by assumption.
    let plan = madd_kernel_plan();
    let initial = relation.outer_initial_obligation(&plan, &roles);
    assert!(
        initial.contains("BIGNUM_FROM_MEMORY_BOUND")
            && initial
                .contains("read (memory :> bytes (word z,8 * p)) (s4:armstate) < 2 EXP (64 * p)")
            && initial.contains("c < 2 EXP (64 * p)"),
        "the initial obligation derives the bound: {initial}"
    );

    // A role map with no captured original carries no addend bound, so the
    // conjunct is derived from the structure, not hard-wired.
    let bare = StateRoleMap::new("s", "s0");
    assert!(bare.addend_bounds().is_empty());
}

/// The outer invariant carries the register and source-array frame the pass
/// simulations read: the bound registers, the array pointers, the counter, and
/// the preserved source arrays.  The destination is deliberately not named
/// (it advances), so it is not part of the frame.
#[test]
fn the_outer_invariant_carries_the_register_frame() {
    let (relation, _steps) = madd_positional_relation();
    let roles = madd_role_map();
    let text = relation.outer_invariant(&roles, "k").unwrap();
    assert!(text.contains("read X0 s = word p"), "{text}");
    assert!(text.contains("read X1 s = word z"), "{text}");
    assert!(text.contains("read X2 s = word m"), "{text}");
    assert!(text.contains("read X3 s = word x"), "{text}");
    assert!(text.contains("read X4 s = word n"), "{text}");
    assert!(text.contains("read X5 s = word y"), "{text}");
    assert!(text.contains("read X9 s = word k"), "{text}");
    assert!(
        text.contains("bignum_from_memory(word x,m) s = a"),
        "{text}"
    );
    assert!(
        text.contains("bignum_from_memory(word y,n) s = b"),
        "{text}"
    );
    // The destination advances, so it contributes no *source* frame fact: it
    // appears only once, as the relation's destination term.
    assert_eq!(
        text.matches("bignum_from_memory(word z,p) s = c").count(),
        1,
        "{text}"
    );
    // The positional relation itself is still present.
    assert!(text.contains("2 EXP (64 * k)"), "{text}");
}

/// The outer-body tactic uses the lowered invariant and decomposes the body into
/// the prologue arithmetic, the inner summary and the epilogue arithmetic.
#[test]
fn the_outer_body_uses_the_lowered_invariant_and_the_inner_summary() {
    let (relation, _steps) = madd_positional_relation();
    let plan = madd_kernel_plan();
    let roles = madd_role_map();
    let body = BodyDecomposition {
        prologue: (5, 20),
        inner: (21, 29),
        epilogue: (30, 34),
        accumulate: (5..=34).collect(),
    };
    let text = relation.outer_body(&plan, &roles, &body).unwrap();
    assert!(
        text.contains("ENSURES_WHILE_UP_TAC `p:num` `pc + 0x10` `pc + 0x84`"),
        "{text}"
    );
    assert!(
        text.contains("bignum_from_memory(word z,p) s")
            && text.contains("2 EXP (64 * k)")
            && text.contains("nsum {"),
        "the invariant is lowered at the loop counter: {text}"
    );
    assert!(text.contains("prologue=("), "{text}");
    assert!(text.contains("inner=("), "{text}");
    assert!(text.contains("epilogue=("), "{text}");
    assert!(
        text.contains("b.ls at the decoded branch point"),
        "the body splits at the decoded branch: {text}"
    );
    assert!(text.contains("ASM_CASES_TAC"), "{text}");
    assert!(text.contains("ENSURES_WHILE_PADOWN_TAC"), "{text}");
    assert!(text.contains("NSUM_CLAUSES_NUMSEG_LT"), "{text}");
    // The inner summary is lowered to state reads with the derived indices.
    assert!(
        text.contains("memory :> bytes64") && text.contains("val (read X9 s)"),
        "the inner product operands are lowered at their derived indices: {text}"
    );
    // The loop index is a parameter, not a fixed word.
    assert!(!text.contains("madd-"), "{text}");
}

/// The inner operand indices are the decoded ones: the post-incremented `x`
/// operand is read at the pass progress `i`, and the counter-indexed `y` operand
/// at `k - i`, so `i + j = k`.  Nothing is assumed row-wise; the sum is the
/// decoded outer counter.
#[test]
fn the_inner_operand_indices_are_derived_from_the_decoded_addresses() {
    let steps = madd_slice();
    let relation = OuterIndexRelation::derive(&steps, "arm", "x9", "x10").unwrap();
    // The decoded operands move oppositely with the inner counter.
    assert_eq!(relation.operand_left.coefficient("x10"), -1);
    assert_eq!(relation.operand_right.coefficient("x10"), 1);
    // Their sum is the outer counter, so the pair is a diagonal of the product.
    assert_eq!(
        relation.operand_left.add(&relation.operand_right),
        LimbIndex::symbol("x9")
    );

    let (left, right) = inner_operand_indices(&relation, "n").unwrap();
    // The first operand starts at the decoded diagonal low limb `a = (k+1)-n`,
    // so its index is `a + progress`; the second is `k - (a + progress)`.
    assert_eq!(
        left,
        IndexExpr::Add(
            Box::new(IndexExpr::Sub(
                Box::new(IndexExpr::Add(
                    Box::new(IndexExpr::Register("x9".to_string())),
                    Box::new(IndexExpr::Const(1)),
                )),
                Box::new(IndexExpr::Term("n".to_string())),
            )),
            Box::new(IndexExpr::Binder)
        ),
        "the x index is the diagonal start plus the pass progress"
    );
    assert_eq!(
        right,
        IndexExpr::Sub(
            Box::new(IndexExpr::Register("x9".to_string())),
            Box::new(left.clone())
        ),
        "the y index is the outer counter minus the x index"
    );

    // A pair that does not travel a diagonal is refused, not guessed.
    let mut not_diagonal = relation.clone();
    not_diagonal.operand_left = LimbIndex::symbol("x10");
    assert!(matches!(
        inner_operand_indices(&not_diagonal, "n"),
        Err(tekmerion::tools::arith_derive::LoweringRefusal::NotADiagonal { .. })
    ));
}

/// The inner summary lowers its accumulator to state reads and its product
/// operands to memory reads at the derived indices, over the decoded extent.
#[test]
fn the_inner_summary_lowers_the_operands_at_their_derived_indices() {
    let (relation, steps) = madd_positional_relation();
    let (summation, contract, _inner) = madd_inner_summary(&steps);
    let outer = compose_outer(&summation, &contract).unwrap();
    let (left, right) = inner_operand_indices(&outer.certificate.contract.index, "n").unwrap();
    let mut roles = madd_role_map();
    // Install the derived indices exactly as the emitter does: the decoded
    // first load gets `left`, the second gets `right`.
    roles = roles.with_register(
        "x11",
        RegisterRole::Limb {
            register: "X11".to_string(),
            array: "x3".to_string(),
            index: Some(left),
        },
    );
    roles = roles.with_register(
        "x12",
        RegisterRole::Limb {
            register: "X12".to_string(),
            array: "x5".to_string(),
            index: Some(right),
        },
    );
    let plan = madd_kernel_plan();
    let text = relation.inner_summary_lowered(&plan, &roles, None).unwrap();
    // The accumulator is lowered, not left typed.
    assert!(
        text.contains("val (read X6 s)") && !text.contains("x6@"),
        "the accumulator is state-lowered: {text}"
    );
    // The product operands are memory reads at `word x` and `word y`.
    assert!(
        text.contains("word_add (word x)") && text.contains("word_add (word y)"),
        "the operands read the decoded arrays: {text}"
    );
    // The `y` index is the outer counter minus `(a + j)`, where `a = (i + 1) - n`
    // is the decoded diagonal start; the extent is stated in the rule's body
    // variable `i`.
    assert!(
        text.contains("(i + 1) - n") && text.contains("(i - "),
        "the y index subtracts the diagonal start from the outer counter: {text}"
    );
    assert!(
        text.contains("MIN (i + 1) m"),
        "the extent is the decoded one: {text}"
    );
    // The inner-entry accumulator is the derived carried value plus the loaded
    // destination limb, not the discarded pre-prologue top word.
    assert!(
        text.contains("(word z)") && text.contains("(8 * (i))"),
        "the destination limb is read at the pass index: {text}"
    );
    assert!(
        text.contains("nsum {"),
        "the diagonal contribution is a core finite sum: {text}"
    );
}

/// The body schedule splits the decoded `b.ls` into the zero-trip branch (empty
/// sum, `NSUM_0`) and the non-empty branch (the lowered inner summary).
#[test]
fn the_body_split_has_both_branches_and_the_empty_sum() {
    let (relation, _steps) = madd_positional_relation();
    let plan = madd_kernel_plan();
    let roles = madd_role_map();
    let body = BodyDecomposition {
        prologue: (5, 20),
        inner: (21, 29),
        epilogue: (30, 34),
        accumulate: (5..=34).collect(),
    };
    let text = relation.outer_body(&plan, &roles, &body).unwrap();
    assert!(text.contains("ASM_CASES_TAC"), "{text}");
    assert!(
        text.contains("= 0` THENL"),
        "the split is on the decoded extent: {text}"
    );
    // The zero-trip branch discharges the empty core prefix sum.
    assert!(text.contains("NSUM_CLAUSES_NUMSEG_LT"), "{text}");
    // Both branches are present: the inner-summary branch and the zero-trip one.
    assert!(text.contains("zero-trip"), "{text}");
    assert!(text.contains("non-empty"), "{text}");
}

/// XCII.148/XCII.149: the `P*` partial-range rule splits its invariant argument
/// with `dest_conj`, so a single relation fails with `Failure("dest_binary")`.
/// The emitted inner invariant is the required pair `P /\ Q`: `P` carries the
/// accumulator relation (with the ghost-captured carried words and the inner
/// binder renamed) *and* the loop counter; `Q` is the `ZF` fact the test point
/// exposes.  The body variable is the rule's `i`.
#[test]
fn the_inner_recursion_emits_the_paired_invariant_the_p_rule_requires() {
    let (relation, steps) = madd_positional_relation();
    let plan = madd_kernel_plan();
    let (summation, contract, _inner) = madd_inner_summary(&steps);
    let outer = compose_outer(&summation, &contract).unwrap();
    let (left, right) = inner_operand_indices(&outer.certificate.contract.index, "n").unwrap();
    let roles = madd_role_map()
        .with_register(
            "x11",
            RegisterRole::Limb {
                register: "X11".to_string(),
                array: "x3".to_string(),
                index: Some(left),
            },
        )
        .with_register(
            "x12",
            RegisterRole::Limb {
                register: "X12".to_string(),
                array: "x5".to_string(),
                index: Some(right),
            },
        )
        .with_entry_ghost("x6", "l0")
        .with_entry_ghost("x7", "h0")
        .with_entry_ghost("x8", "c0");
    let text = relation
        .inner_recursion_lowered(&plan, &roles)
        .expect("the inner recursion lowers");
    assert!(text.contains("ENSURES_WHILE_PADOWN_TAC"), "{text}");
    // The progress binder is typed and fresh.  It must avoid the outer body
    // variable `i` *and* the statement's pass count `p` (the threaded outer
    // relation names `p`, so a binder called `p` would capture it).
    let binder = text
        .split("`\\")
        .nth(1)
        .and_then(|rest| rest.split(":num s.").next())
        .expect("the invariant has a typed binder")
        .to_string();
    assert!(
        !binder.is_empty() && binder != "i" && binder != "p",
        "binder {binder}: {text}"
    );
    // `P` carries the accumulator relation and the counter; `Q` is the flag.
    assert!(
        text.contains(&format!("/\\ (read X10 s = word {binder}))"))
            && text.contains(&format!("(read ZF s <=> {binder} = 0)")),
        "the pair is `(relation /\\ counter) /\\ flag`: {text}"
    );
    // The outer additive relation (with the entry ghosts) is threaded through
    // `P` so the exit can derive the recurrence at `i + 1`.
    assert!(
        text.contains("bignum_from_memory(word z,p)")
            && text.contains("2 EXP (64 * i) * (2 EXP 64*h0 + l0)"),
        "the outer relation is threaded through the inner invariant: {text}"
    );
    // The carried words are ghosts; the discarded pre-prologue top word `c0`
    // does not appear in the invariant.
    assert!(
        text.contains("l0") && text.contains("h0"),
        "the carried entry words are ghost-captured: {text}"
    );
    assert!(
        !text.contains("c0"),
        "the pre-prologue top word is not part of the inner entry: {text}"
    );
    assert!(
        !text.contains("s0"),
        "the entry state does not leak: {text}"
    );
    // The operands read the diagonal start `a = (i + 1) - n` plus the binder.
    assert!(
        text.contains("(i + 1) - n") && text.contains("(i - "),
        "the operands are indexed at the derived diagonal limbs: {text}"
    );
    // The extent is stated in the rule's fresh body variable, not the binder.
    assert!(text.contains("MIN (i + 1) m"), "{text}");
    // The partial sum depends on the remaining count `p`.
    assert!(
        text.contains(&format!(") - ({binder})}}")),
        "the partial sum tracks the loop progress: {text}"
    );
}

/// XCII.149: the five remaining `madd` obligations are emitted from the typed
/// relation, the decoded plan and the decoded body ranges.  The inner body uses
/// the setup's genuine `ACCUMULATE_*` lemmas without restating the arithmetic,
/// the operands are read at the derived diagonal limbs, and the exit carries the
/// full diagonal into the outer invariant.
#[test]
fn the_five_madd_obligations_are_emitted_from_the_decoded_plan() {
    let (relation, steps) = madd_positional_relation();
    let plan = madd_kernel_plan();
    let (summation, contract, _inner) = madd_inner_summary(&steps);
    let outer = compose_outer(&summation, &contract).unwrap();
    let (left, right) = inner_operand_indices(&outer.certificate.contract.index, "n").unwrap();
    let roles = madd_role_map()
        .with_register(
            "x11",
            RegisterRole::Limb {
                register: "X11".to_string(),
                array: "x3".to_string(),
                index: Some(left.clone()),
            },
        )
        .with_register(
            "x12",
            RegisterRole::Limb {
                register: "X12".to_string(),
                array: "x5".to_string(),
                index: Some(right),
            },
        )
        .with_entry_ghost("x6", "l0")
        .with_entry_ghost("x7", "h0")
        .with_entry_ghost("x8", "c0");
    let body = BodyDecomposition {
        prologue: (5, 20),
        inner: (21, 29),
        epilogue: (30, 34),
        accumulate: (5..=34).collect(),
    };
    let text = relation
        .discharge_obligations(&plan, &roles, &body)
        .expect("the obligations are emitted");

    for section in [
        "(1) inner initial",
        "(2) inner body",
        "(3a) inner exit",
        "(3b) inner exit",
        "(4a) outer prologue",
        "(4b) outer epilogue",
        "(5) outer exit",
    ] {
        assert!(text.contains(section), "missing {section}: {text}");
    }
    // The inner body cites the setup's accumulator lemmas, never restating them.
    assert!(
        text.contains("ACCUMULATE_MUL") && text.contains("ACCUMULATE_ADC"),
        "{text}"
    );
    assert!(text.contains("ARM_ACCSTEPS_TAC"), "{text}");
    // The zero-trip exit is the core empty prefix sum.
    assert!(text.contains("NSUM_CLAUSES_NUMSEG_LT"), "{text}");
    // The operands are read at the derived diagonal limbs `a + j` / `i - (a + j)`.
    assert!(
        text.contains("(i + 1) - n") && text.contains("(i - "),
        "the operands use the derived diagonal indices: {text}"
    );
    // The inner-entry accumulator is the carried value plus the destination limb.
    assert!(
        text.contains("(word z)") && text.contains("(8 * (i))"),
        "the destination limb is read at the pass index: {text}"
    );
    // The outer exit still names the terminal bridge lemmas.
    for lemma in ["BIGDIGITSUM_WORKS", "NSUM_NSUM_PRODUCT", "NSUM_SUPERSET"] {
        assert!(text.contains(lemma), "the outer exit cites {lemma}: {text}");
    }

    // The emission follows the decoded ranges, not a fixed string.
    let mut moved = body.clone();
    moved.epilogue = (31, 37);
    let moved_text = relation
        .discharge_obligations(&plan, &roles, &moved)
        .unwrap();
    assert_ne!(text, moved_text, "the epilogue range is decoded, not fixed");
    assert!(moved_text.contains("(1--8)"), "{moved_text}");

    // Renaming the right operand length changes the derived indices.
    let mut renamed = plan.clone();
    renamed.len_n = "n2".to_string();
    let (left2, _) = inner_operand_indices(&outer.certificate.contract.index, "n2").unwrap();
    assert_ne!(left, left2, "the diagonal start tracks the operand length");
}

/// XCII.154: the `madd` close cites the XCII.153 library lemmas at the exact
/// goals they discharge.  The 192-bit accumulator congruence cites
/// `EQUAL_FROM_CONGRUENT_REAL` with the `A < B^3` window from `ACC_BOUND_3WORD`;
/// the `nsum` split cites `TRUNC_SPLIT`/`DIAG_TRUNC`/`NSUM_SUPERSET`; the outer
/// exit cites `BRIDGE_POS` and `CARRY_TERM`.  Each citation sits in the section
/// that owns the goal, so it cannot drift to an unrelated obligation.
#[test]
fn the_madd_close_cites_the_library_lemmas_at_their_goals() {
    let (relation, steps) = madd_positional_relation();
    let plan = madd_kernel_plan();
    let (summation, contract, _inner) = madd_inner_summary(&steps);
    let outer = compose_outer(&summation, &contract).unwrap();
    let (left, right) = inner_operand_indices(&outer.certificate.contract.index, "n").unwrap();
    let roles = madd_role_map()
        .with_register(
            "x11",
            RegisterRole::Limb {
                register: "X11".to_string(),
                array: "x3".to_string(),
                index: Some(left),
            },
        )
        .with_register(
            "x12",
            RegisterRole::Limb {
                register: "X12".to_string(),
                array: "x5".to_string(),
                index: Some(right),
            },
        )
        .with_entry_ghost("x6", "l0")
        .with_entry_ghost("x7", "h0")
        .with_entry_ghost("x8", "c0");
    let body = BodyDecomposition {
        prologue: (5, 20),
        inner: (21, 29),
        epilogue: (30, 34),
        accumulate: (5..=34).collect(),
    };
    let text = relation
        .discharge_obligations(&plan, &roles, &body)
        .expect("the obligations are emitted");

    let inner_body = text.find("(2) inner body").expect("inner body section");
    let inner_exit = text.find("(3b) inner exit").expect("inner exit section");
    let outer_prologue = text
        .find("(4a) outer prologue")
        .expect("outer prologue section");
    let outer_exit = text.find("(5) outer exit").expect("outer exit section");

    // The inner bundle's congruence: `EQUAL_FROM_CONGRUENT_REAL` at B^3, with the
    // window proved by `ACC_BOUND_3WORD`.
    let body_section = &text[inner_body..inner_exit];
    for lemma in ["EQUAL_FROM_CONGRUENT_REAL", "ACC_BOUND_3WORD"] {
        assert!(
            body_section.contains(lemma),
            "the inner body cites {lemma} at its goal: {body_section}"
        );
    }
    // The `nsum` split owns the inner exit.
    let exit_section = &text[inner_exit..outer_prologue];
    for lemma in ["TRUNC_SPLIT", "DIAG_TRUNC", "NSUM_SUPERSET"] {
        assert!(
            exit_section.contains(lemma),
            "the inner exit cites {lemma} at its goal: {exit_section}"
        );
    }
    // The outer exit cites the terminal bridge and the returned carry.
    let outer_exit_section = &text[outer_exit..];
    for lemma in ["BRIDGE_POS", "CARRY_TERM"] {
        assert!(
            outer_exit_section.contains(lemma),
            "the outer exit cites {lemma} at its goal: {outer_exit_section}"
        );
    }
    // The citations follow the parsed operands rather than a fixed string.
    let mut renamed = plan.clone();
    renamed.operand_a = "u".to_string();
    let renamed_text = relation.terminal_bridge(&renamed);
    assert!(
        renamed_text.contains("lowdigits (u * b + c)"),
        "the bridge tracks the parsed operand: {renamed_text}"
    );
}

/// XCII.155 / T11.27.6: the outer exit names the operand reads as value functions
/// over the exit state before `BRIDGE_POS` is applied, so the higher-order
/// matcher can abstract the index function.  The inline memory read defeats the
/// matcher because its argument is a compound term, not a variable.  The emitted
/// exit also carries the inlined MEM2BIG fact and the register linkage the
/// returned carry needs (`read X0 s3 = read X6 s3`).
#[test]
fn the_outer_exit_names_the_operand_reads_for_bridge_pos() {
    let (relation, _steps) = madd_positional_relation();
    let plan = madd_kernel_plan();
    let roles = madd_role_map();
    let text = relation
        .outer_exit_attachment(&plan, &roles, "s3")
        .expect("the exit attachment is emitted");

    // The two source operands are named `dA`, `dB` over the exit state.  The body
    // is the inline read with the index replaced by the bound `u`.
    assert!(
        text.contains("ABBREV_TAC `dA = \\u:num. val (read (memory :> bytes64 (word_add (word x) (word (8 * (u))))) s3)`"),
        "the x operand is named dA over s3: {text}"
    );
    assert!(
        text.contains("ABBREV_TAC `dB = \\u:num. val (read (memory :> bytes64 (word_add (word y) (word (8 * (u))))) s3)`"),
        "the y operand is named dB over s3: {text}"
    );

    // The restated relation applies the value functions, so the operand read is
    // no longer inline inside the sum (it survives only in the ABBREV bodies).
    let relation_section = text
        .find("the exit relation, restated")
        .map(|at| &text[at..])
        .expect("the restated relation is emitted");
    assert!(
        relation_section.contains("dA ("),
        "the relation applies dA: {relation_section}"
    );
    assert!(
        relation_section.contains("dB ("),
        "the relation applies dB: {relation_section}"
    );

    // MEM2BIG is carried inline (the standalone ISPECL fails on the polymorphic
    // state type) and the returned-carry register linkage is named.
    assert!(text.contains("bigdigit"), "MEM2BIG is carried: {text}");
    assert!(
        text.contains("read X0 s3 = read X6 s3"),
        "the decoded mov linkage is carried: {text}"
    );
    assert!(
        text.contains("< 2 EXP (64 * p)"),
        "the destination bound mem < B^p is carried: {text}"
    );

    // The two library lemmas are applied at the exit.
    for lemma in ["BRIDGE_POS", "CARRY_TERM"] {
        assert!(text.contains(lemma), "the exit applies {lemma}: {text}");
    }

    // XCII.156: the emitted sequence captures the returned carry before the
    // decoded `mov x0,x6` and assembles conjunct 1 from the library lemmas.
    for marker in [
        "GHOST_INTRO_TAC",
        "SUM_RECOVER",
        "REINDEX",
        "DIAG_TRUNC",
        "CONJ1",
    ] {
        assert!(
            text.contains(marker),
            "the exit sequence names {marker}: {text}"
        );
    }
    // XCII.157: the invariant carries `c < 2 EXP (64 * p)` (the specification's
    // p-word addend bignum), so the returned carry's `CARRY_TERM` premise holds.
    assert!(
        text.contains("c < 2 EXP (64 * p)"),
        "the returned-carry bound is carried: {text}"
    );
    assert!(
        text.contains("EXIT_CARRY") && text.contains("PROD_BOUND"),
        "conjunct 2 applies the carried-carry package: {text}"
    );

    // The naming is data-driven: renaming one operand array changes the source
    // value and hence the emitted direction, staying general over the family.
    let mut renamed = plan.clone();
    renamed.operand_a = "u".to_string();
    let renamed_text = relation
        .outer_exit_attachment(&renamed, &roles, "s3")
        .expect("the renamed exit attachment is emitted");
    assert_ne!(
        text, renamed_text,
        "the attachment tracks the parsed operands"
    );
}

/// An unbound array token is refused, not silently rendered.
#[test]
fn the_lowering_refuses_an_unbound_array() {
    let roles = StateRoleMap::new("s", "s0");
    let sum = PositionalSum::new(
        PositionalRole::Destination,
        ValueTerm::MemoryElement {
            array: "q".to_string(),
            index: IndexVar::new("t"),
            fresh: true,
        },
        "t",
        "P",
        BasePoly::constant(1),
    )
    .unwrap();
    assert!(roles
        .lower_positional_sum(&sum, ProgramPoint::Current)
        .is_err());
}

/// XCII.338: the outer initial obligation is architecture-parametric.  The typed
/// form emits the selected simulation tactic and state type; the ARM wrapper
/// stays byte-identical.
#[test]
fn the_outer_initial_obligation_selects_the_x86_simulation_vocabulary() {
    let (relation, _steps) = madd_positional_relation();
    let roles = madd_role_map();
    let plan = madd_kernel_plan();
    let arm = relation.outer_initial_obligation(&plan, &roles);
    assert!(arm.contains("ARM_SIM_TAC"), "{arm}");
    assert!(arm.contains("(s4:armstate)"), "{arm}");
    let x86 = relation.outer_initial_obligation_typed(&plan, &roles, "x86state", "X86_SIM_TAC", 7);
    assert!(x86.contains("X86_SIM_TAC"), "{x86}");
    assert!(x86.contains("(1--7)"), "{x86}");
    // T11.66.3: the head state is the *decoded* preamble length (`s7`), not the
    // fixed ARM four-step `s4`; the old constant could never name the state the
    // x86 simulation reaches.
    assert!(x86.contains("(s7:x86state)"), "{x86}");
    assert!(!x86.contains("(s4:x86state)"), "{x86}");
    assert!(!x86.contains(":armstate"), "{x86}");
}

/// XCII.338: the remainder complement is stated over the selected state type.
/// The ARM constructor is unchanged; the typed constructor emits `:x86state`.
#[test]
fn the_remainder_complement_is_state_parametric() {
    let arm = tekmerion::tools::arith_derive::RemainderGhost::from_decoded("z", "i", "p", "s1");
    assert!(
        arm.expression().contains("(s1:armstate)"),
        "{}",
        arm.expression()
    );
    let x86 = tekmerion::tools::arith_derive::RemainderGhost::from_decoded_in_state(
        "z", "i", "p", "s1", "x86state",
    );
    assert!(
        x86.expression().contains("(s1:x86state)"),
        "{}",
        x86.expression()
    );
    assert!(
        !x86.expression().contains(":armstate"),
        "{}",
        x86.expression()
    );
}

// ---------------------------------------------------------------------------
// T11.59.7.1 — generated unrolled `muladd10` streams
// ---------------------------------------------------------------------------

fn x86_step(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
    Step {
        index,
        mnemonic: mnemonic.to_string(),
        operands: operands.iter().map(|s| s.to_string()).collect(),
        raw: String::new(),
        address,
    }
}

/// Build a guarded unrolled `muladd10` step stream: `k` copies of the limb
/// step, a `cmp <counter>, <bound>; jae <shared test>` guard after every copy
/// but the last, the shared `cmp`/`jb` back edge, and the return move.  The
/// zero-trip `je` targets the return move, so the stream is semantics-preserving
/// for every trip count.  The constant addresses are irrelevant to the decoder;
/// only their ordering and the branch targets matter.
fn muladd_unrolled_steps(k: usize) -> Vec<Step> {
    let preamble = 5usize;
    let windows = k * 7;
    let guards = k.saturating_sub(1) * 2;
    let head_addr = (preamble * 4) as i64;
    let test_addr = head_addr + ((windows + guards) * 4) as i64;
    let result_addr = test_addr + 8;
    let mut steps = Vec::new();
    let mut index = 0usize;
    let mut push = |mnemonic: &str, operands: &[String]| {
        steps.push(x86_step(
            index + 1,
            (index * 4) as i64,
            mnemonic,
            &operands.iter().map(String::as_str).collect::<Vec<_>>(),
        ));
        index += 1;
    };
    let op = |s: &str| s.to_string();
    push("mov", &[op("rcx"), op("rdx")]);
    push("test", &[op("rdi"), op("rdi")]);
    push("je", &[format!("0x{result_addr:x} <return>")]);
    push("xor", &[op("r8"), op("r8")]);
    push("mov", &[op("r9d"), op("0xa")]);
    for copy in 0..k {
        push("mov", &[op("rax"), op("qword ptr [rsi+r8*8]")]);
        push("mul", &[op("r9")]);
        push("add", &[op("rax"), op("rcx")]);
        push("mov", &[op("qword ptr [rsi+r8*8]"), op("rax")]);
        push("adc", &[op("rdx"), op("0x0")]);
        push("mov", &[op("rcx"), op("rdx")]);
        push("inc", &[op("r8")]);
        if copy + 1 < k {
            push("cmp", &[op("r8"), op("rdi")]);
            push("jae", &[format!("0x{test_addr:x} <test>")]);
        }
    }
    push("cmp", &[op("r8"), op("rdi")]);
    push("jb", &[format!("0x{head_addr:x} <loop>")]);
    push("mov", &[op("rax"), op("rcx")]);
    push("ret", &[]);
    steps
}

/// The positions of the indexed limb loads in a generated stream, in order.
fn muladd_load_positions(steps: &[Step]) -> Vec<usize> {
    steps
        .iter()
        .enumerate()
        .filter(|(_, step)| {
            step.mnemonic == "mov"
                && step.operands.first().map(String::as_str) == Some("rax")
                && step
                    .operands
                    .get(1)
                    .map(|operand| operand.starts_with("qword ptr [rsi+r8*"))
                    .unwrap_or(false)
        })
        .map(|(position, _)| position)
        .collect()
}

#[test]
fn a_generated_single_copy_muladd_stream_still_decodes_as_k_one() {
    let steps = muladd_unrolled_steps(1);
    let plan = tekmerion::tools::arith_derive::decode_muladd_const(&steps)
        .expect("the k=1 generated stream decodes exactly as before");
    assert_eq!(plan.unroll_factor, 1);
    assert_eq!(
        plan.limb_stride, 1,
        "a single-copy invariant steps by B, not B^k"
    );
    assert_eq!(plan.copy_offsets, vec![0]);
    assert_eq!(plan.copy_load_steps, vec![plan.load_step]);
    assert_eq!(plan.copy_store_steps, vec![plan.store_step]);
    assert_eq!(plan.counter, "R8");
    assert_eq!(plan.base, "RSI");
    assert_eq!(plan.stride, 8);
    assert_eq!(plan.multiplier, 10);
    assert_eq!(plan.multiplier_register, "R9");
    assert_eq!(plan.carry, "RCX");
    assert_eq!(plan.accumulator, "RAX");
    assert_eq!(plan.high, "RDX");
    assert_eq!(plan.addend, "RDX");
    assert_eq!(plan.result, "RAX");
    assert!(
        tekmerion::tools::arith_derive::decode_muladd_const_answer(&steps).is_some(),
        "the single destination store is still the answer footprint"
    );
}

#[test]
fn a_generated_two_and_four_copy_muladd_stream_decodes_with_the_right_weight() {
    for k in [2usize, 4] {
        let steps = muladd_unrolled_steps(k);
        let plan = tekmerion::tools::arith_derive::decode_muladd_const(&steps)
            .unwrap_or_else(|| panic!("the guarded {k}-copy unroll decodes"));
        assert_eq!(plan.unroll_factor, k);
        assert_eq!(
            plan.limb_stride, k,
            "the shared invariant advances the limb index by {k}, weight B^{k}, not B"
        );
        assert_eq!(plan.copy_offsets.len(), k, "one offset per limb copy");
        assert_eq!(plan.copy_load_steps.len(), k);
        assert_eq!(plan.copy_store_steps.len(), k);
        // A copy is seven arithmetic steps; the guarded gap is two steps.
        let expected: Vec<usize> = (0..k).map(|copy| copy * 9).collect();
        assert_eq!(plan.copy_offsets, expected);
        // The limbs processed per full iteration are k, not one.
        assert_eq!(plan.limb_stride, plan.unroll_factor);
        assert!(
            tekmerion::tools::arith_derive::decode_muladd_const_answer(&steps).is_some(),
            "the {k} destination stores are the answer footprint"
        );
    }
}

#[test]
fn a_generated_unrolled_copy_with_a_wrong_stride_is_refused() {
    let mut steps = muladd_unrolled_steps(2);
    let loads = muladd_load_positions(&steps);
    steps[loads[1]].operands[1] = "qword ptr [rsi+r8*4]".to_string();
    let reason = tekmerion::tools::arith_derive::decode_muladd_const_detailed(&steps)
        .expect_err("a disagreeing stride must be refused");
    assert!(
        reason.contains("unrolled copy 1 differs from copy 0 at relative step 0"),
        "the refusal names the copy and step: {reason}"
    );
    assert_eq!(
        tekmerion::tools::arith_derive::decode_muladd_const(&steps),
        None
    );
}

#[test]
fn a_generated_unrolled_copy_with_a_wrong_register_is_refused() {
    let mut steps = muladd_unrolled_steps(2);
    let loads = muladd_load_positions(&steps);
    steps[loads[1]].operands[0] = "rbx".to_string();
    let reason = tekmerion::tools::arith_derive::decode_muladd_const_detailed(&steps)
        .expect_err("a disagreeing register must be refused");
    assert!(
        reason.contains("unrolled copy 1 differs from copy 0 at relative step 0"),
        "the refusal names the copy and step: {reason}"
    );
    assert_eq!(
        tekmerion::tools::arith_derive::decode_muladd_const(&steps),
        None
    );
}

#[test]
fn a_generated_misaligned_unrolled_copy_is_refused() {
    let mut steps = muladd_unrolled_steps(2);
    // Insert an extra step inside the guard gap after the first copy: the next
    // copy's load then starts three steps later instead of two.
    let guard = steps
        .iter()
        .position(|step| step.mnemonic == "jae")
        .expect("the guarded unroll has a guard branch");
    steps.insert(guard + 1, x86_step(0, steps[guard].address, "nop", &[]));
    let reason = tekmerion::tools::arith_derive::decode_muladd_const_detailed(&steps)
        .expect_err("a misaligned copy must be refused");
    assert!(
        reason.contains("partial or misaligned copy"),
        "the refusal names the misalignment: {reason}"
    );
    assert_eq!(
        tekmerion::tools::arith_derive::decode_muladd_const(&steps),
        None
    );
}

// ---------------------------------------------------------------------------
// T11.60.7.1 — discovery labels are candidates until certified
// ---------------------------------------------------------------------------

// A label produced at a construction site is a `DerivedCandidate`; it must not
// contribute to the certified-discovery or accepted-proof metrics.
#[test]
fn a_derived_candidate_is_not_a_certified_discovery() {
    let label = DiscoveryLabel::derived_candidate();
    assert_eq!(label.level(), CertificationLevel::DerivedCandidate);
    assert!(!label.counts_as_certified_discovery());
    assert!(!label.counts_as_accepted_proof());
    assert_eq!(certified_discovery_count([label.level()]), 0);
    assert_eq!(accepted_proof_count([label.level()]), 0);
}

// A certificate that replays mints the witness that alone raises the relation
// it verified to an *algebraic* `CertifiedDerivation`.  That counts as a
// certified discovery but not as an accepted proof (T11.61.1.2).
#[test]
fn a_replayed_certificate_yields_a_counted_certification() {
    let (first, second) = two_write_chain();
    let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");
    let relation = composed.certificate.result.relation();
    let witness = composed
        .certificate
        .certify()
        .expect("the certificate replays");
    assert_eq!(
        witness.relation_digest(),
        tekmerion::tools::arith_derive::relation_digest(&relation),
        "the witness is bound to the relation the checker verified"
    );
    let witness = witness.with_kernel(KernelWitness::new(
        "MONT_PROLOGUE_FOLD",
        MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
        relation_digest(&relation),
    ));
    let label = DiscoveryLabel::for_relation(&relation)
        .certified_derivation(witness)
        .expect("the witness names the candidate's relation");
    assert_eq!(label.level(), CertificationLevel::CertifiedDerivation);
    assert!(label.counts_as_certified_discovery());
    assert!(label.counts_as_algebraic_certification());
    assert!(!label.counts_as_machine_semantic_certification());
    assert!(
        !label.counts_as_accepted_proof(),
        "an algebraic elimination certificate is not a machine-code correctness theorem"
    );
    assert_eq!(certified_discovery_count([label.level()]), 1);
    assert_eq!(algebraic_certification_count([label.level()]), 1);
    assert_eq!(machine_semantic_certification_count([label.level()]), 0);
    assert_eq!(accepted_proof_count([label.level()]), 0);
}

// A witness minted for relation A must not promote an unrelated candidate B.
#[test]
fn a_witness_for_one_relation_cannot_promote_another() {
    let (first, second) = two_write_chain();
    let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");
    let witness = composed
        .certificate
        .certify()
        .expect("the certificate replays");

    let mut unrelated = LinearEquation::zero();
    unrelated.add_term(Quantity::value("unrelated"), BasePoly::constant(1));
    let candidate = DiscoveryLabel::for_relation(&unrelated);
    match candidate.certified_derivation(witness) {
        Err(PromotionRefusal::RelationMismatch { candidate, witness }) => {
            assert_eq!(
                candidate,
                tekmerion::tools::arith_derive::relation_digest(&unrelated)
            );
            assert_ne!(candidate, witness, "the two relations are distinct");
        }
        Ok(label) => panic!("a witness for another relation must not promote: {label:?}"),
        Err(other) => panic!("expected a relation mismatch, got {other:?}"),
    }
}

// A hand-constructed candidate cannot masquerade as certified: a certificate
// that does not replay mints no witness, and a label built by hand is stuck at
// the candidate level.  An unbound candidate cannot be promoted even by a
// valid witness.
#[test]
fn a_hand_constructed_candidate_cannot_masquerade_as_certified() {
    let (first, second) = two_write_chain();
    let mut tampered = compose_steps(&first, &second, 64, false).expect("the two writes compose");
    tampered.certificate.result.terms[0].coefficient = BasePoly::constant(2);
    assert!(
        tampered.certificate.certify().is_err(),
        "a certificate that does not replay must not mint a witness"
    );

    let label = DiscoveryLabel::derived_candidate();
    assert_eq!(label.level(), CertificationLevel::DerivedCandidate);
    assert!(!label.counts_as_certified_discovery());
    assert_eq!(certified_discovery_count([label.level()]), 0);

    // Even a genuine witness cannot promote a label that names no relation.
    let (first, second) = two_write_chain();
    let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");
    let witness = composed
        .certificate
        .certify()
        .expect("the certificate replays");
    assert_eq!(
        label.certified_derivation(witness),
        Err(PromotionRefusal::CandidateIsUnbound)
    );
}

// T11.62.6.1 — promotion compares the whole checked object.  A label bound to
// a certificate that names the same relation under a different context is
// refused, and the promoted label retains relation, context, certificate and
// checker.
#[test]
fn a_certificate_under_another_context_cannot_promote_the_genuine_label() {
    let (first, second) = two_write_chain();
    let genuine = compose_steps(&first, &second, 64, false).expect("the two writes compose");
    let relation = genuine.certificate.result.relation();

    let genuine_witness = genuine
        .certificate
        .certify()
        .expect("the genuine certificate replays");
    let genuine_context = genuine_witness.context_digest().to_string();
    let genuine_certificate = genuine_witness.certificate_digest().to_string();
    let genuine_witness = genuine_witness.with_kernel(KernelWitness::new(
        "MONT_PROLOGUE_FOLD",
        MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
        relation_digest(&relation),
    ));

    // A second certificate for the *same* result relation: one redundant
    // equation with a zero multiplier replays to the same combined relation but
    // changes the context and the certificate digest.
    let mut extended = genuine.certificate.clone();
    extended.equations.push(CertificateEquation {
        label: "redundant".to_string(),
        terms: Vec::new(),
    });
    extended.multipliers.push(BasePoly::constant(0));
    let extended_witness = extended
        .certify()
        .expect("a zero-multiplier redundant equation replays");
    let extended_context = extended_witness.context_digest().to_string();
    let extended_certificate = extended_witness.certificate_digest().to_string();
    let extended_witness = extended_witness.with_kernel(KernelWitness::new(
        "MONT_PROLOGUE_FOLD",
        MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
        relation_digest(&relation),
    ));
    assert_eq!(extended.result.relation(), relation);
    assert_eq!(
        extended_witness.relation_digest(),
        genuine_witness.relation_digest(),
        "both certificates name the same relation"
    );
    assert_ne!(extended_context, genuine_context);
    assert_ne!(extended_certificate, genuine_certificate);

    // The genuine label and witness are admitted and retain all four digests.
    let promoted = genuine
        .certificate
        .candidate_label()
        .certified_derivation(genuine_witness)
        .expect("the candidate names the certified object");
    assert_eq!(promoted.level(), CertificationLevel::CertifiedDerivation);
    assert!(promoted.is_fully_bound());
    assert_eq!(promoted.context_digest(), Some(genuine_context.as_str()));
    assert_eq!(
        promoted.certificate_digest(),
        Some(genuine_certificate.as_str())
    );
    assert_eq!(
        promoted.checker_identity(),
        Some(tekmerion::tools::arith_derive::ELIMINATION_CHECKER_IDENTITY)
    );

    // The genuine label claims the genuine context; the other certificate's
    // witness must refuse.
    let refusal = genuine
        .certificate
        .candidate_label()
        .certified_derivation(extended_witness)
        .expect_err("a witness for another context must not promote this label");
    match refusal {
        PromotionRefusal::ContextMismatch { candidate, witness } => {
            assert_eq!(candidate, genuine_context);
            assert_eq!(witness, extended_context);
            assert_ne!(candidate, witness);
        }
        other => panic!("expected a context mismatch, got {other:?}"),
    }
}

// T11.62.6.1 — a witness minted for one certificate cannot be presented to a
// label that claims another, even when the relation is identical.
#[test]
fn a_witness_cannot_be_reused_for_a_different_certificate() {
    let (first, second) = two_write_chain();
    let genuine = compose_steps(&first, &second, 64, false).expect("the two writes compose");

    let mut extended = genuine.certificate.clone();
    extended.equations.push(CertificateEquation {
        label: "redundant".to_string(),
        terms: Vec::new(),
    });
    extended.multipliers.push(BasePoly::constant(0));
    assert_eq!(
        extended.result.relation(),
        genuine.certificate.result.relation()
    );

    // Label for the extended certificate, witness for the genuine one.
    let refusal = extended
        .candidate_label()
        .certified_derivation(
            genuine
                .certificate
                .certify()
                .expect("the genuine certificate replays"),
        )
        .expect_err("the witness belongs to a different certificate");
    assert!(matches!(refusal, PromotionRefusal::ContextMismatch { .. }));

    // Label for the genuine certificate, witness for the extended one.
    let refusal = genuine
        .certificate
        .candidate_label()
        .certified_derivation(
            extended
                .certify()
                .expect("the extended certificate replays"),
        )
        .expect_err("the witness belongs to a different certificate");
    assert!(matches!(refusal, PromotionRefusal::ContextMismatch { .. }));
}

// T11.62.6.1 — the fully matching case is admitted, and every digest the
// witness carried is retained in the promoted label.
#[test]
fn the_promoted_label_retains_the_complete_checked_object() {
    let (first, second) = two_write_chain();
    let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");
    let witness = composed
        .certificate
        .certify()
        .expect("the certificate replays");
    let relation = witness.relation_digest().to_string();
    let context = witness.context_digest().to_string();
    let certificate = witness.certificate_digest().to_string();
    let checker = witness.checker_identity();
    let witness = witness.with_kernel(KernelWitness::new(
        "MONT_PROLOGUE_FOLD",
        MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
        relation.clone(),
    ));

    let promoted = composed
        .certificate
        .candidate_label()
        .certified_derivation(witness)
        .expect("relation, context, certificate and checker all match");

    assert!(promoted.is_fully_bound());
    assert_eq!(promoted.relation_digest(), Some(relation.as_str()));
    assert_eq!(promoted.context_digest(), Some(context.as_str()));
    assert_eq!(promoted.certificate_digest(), Some(certificate.as_str()));
    assert_eq!(promoted.checker_identity(), Some(checker));
}

#[test]
fn the_construction_record_records_its_certification_level() {
    assert_eq!(
        Derivation::Discovered.certification_level(),
        CertificationLevel::CertifiedDerivation
    );
    assert_eq!(
        Derivation::Fallback.certification_level(),
        CertificationLevel::DerivedCandidate
    );
    assert_eq!(
        Derivation::Unchecked("mismatch".to_string()).certification_level(),
        CertificationLevel::DerivedCandidate
    );
    assert_eq!(
        Derivation::Unsupported("no inputs".to_string()).certification_level(),
        CertificationLevel::DerivedCandidate
    );

    let mut decoded = LinearEquation::zero();
    decoded.add_term(Quantity::value("a"), BasePoly::constant(1));
    decoded.add_term(Quantity::value("b"), BasePoly::constant(-1));
    let mut step = LinearEquation::zero();
    step.add_term(Quantity::value("A"), BasePoly::constant(1));
    step.add_term(Quantity::value("B"), BasePoly::constant(-1));
    let empty = LinearEquation::zero();

    let record = DerivationRecord::check(
        &decoded,
        &step,
        &decoded,
        &step,
        &step,
        &empty,
        vec![
            ("a".to_string(), "A".to_string()),
            ("b".to_string(), "B".to_string()),
        ],
    );
    assert_eq!(record.construction, Derivation::Discovered);
    assert_eq!(
        record.certification,
        CertificationLevel::CertifiedDerivation
    );

    let wrong = DerivationRecord::check(
        &decoded,
        &step,
        &decoded,
        &step,
        &step,
        &empty,
        vec![
            ("a".to_string(), "C".to_string()),
            ("b".to_string(), "B".to_string()),
        ],
    );
    assert_eq!(wrong.certification, CertificationLevel::DerivedCandidate);
}

// T11.62.1: the new range engine is reachable from the existing range-fact
// pipeline.  A decoded-width fact (`RangeFact::limb`) is adopted as an engine
// upper bound and the same `x < B` obligation is derived.
#[test]
fn the_range_engine_adopts_the_existing_range_fact_layer() {
    let fact = RangeFact::limb(Quantity::value("x"), 64);
    let mut engine = RangeEngine::new(64);
    let x = engine.declare("x");
    engine
        .adopt_upper(x, fact.upper.as_ref().expect("a limb has an upper bound"))
        .expect("the concrete limb bound is adoptable");

    let obligation = EngineRangeObligation::arithmetic(
        RangeSubject::new("test:engine", "adopted-fact", "entry"),
        Quantity::value("x"),
        Poly::symbol(x),
        EngineBound::LessThanBasePower(1),
        "the adopted RangeFact::limb bound",
    );
    match engine.derive(&obligation) {
        RangeAnswer::Certified(_) => {}
        other => panic!("the adopted fact must close x < B: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// T11.77.22 -- general sequential-phase assembly
// ---------------------------------------------------------------------------

use tekmerion::tools::arith_derive::{
    assemble_sequential, check_interface, order_phases, BindingKind, EntryValue, PhaseBoundary,
    PhaseEntry, SequentialPhase, SequentialRefusal, StoredLocation,
};

/// A decoded x86 two-loop shape: the carry-save multiply-accumulate principal
/// loop and the stored-limb carry-propagation tail, with the handoff between
/// them.  The branch operands are *raw* (objdump) offsets, four bytes above the
/// trimmed step addresses, exactly as the disassembler emits them.
fn sequential_x86_fixture() -> (Vec<Step>, Vec<SequentialPhase>) {
    let steps = addressed(&[
        (0x00, "adc", "r11 [rsi+r10*8]"),
        (0x04, "sbb", "rbx rbx"),
        (0x08, "mov", "rax [r8+r10*8]"),
        (0x0c, "mul", "r9"),
        (0x10, "sub", "rdx rbx"),
        (0x14, "add", "rax r11"),
        (0x18, "mov", "[rsi+r10*8] rax"),
        (0x1c, "mov", "r11 rdx"),
        (0x20, "inc", "r10"),
        (0x24, "dec", "rcx"),
        (0x28, "jne", "0x4"),
        (0x2c, "adc", "r11 0x0"),
        (0x30, "nop", ""),
        (0x34, "adc", "[rsi+r10*8] r11"),
        (0x38, "inc", "r10"),
        (0x3c, "dec", "rdi"),
        (0x40, "jne", "0x38"),
        (0x44, "ret", ""),
    ]);
    let principal = SequentialPhase {
        index: 0,
        head_step: 0,
        tail_step: 10,
        test_step: 10,
        counter: "rcx".to_string(),
    };
    let tail = SequentialPhase {
        index: 1,
        head_step: 13,
        tail_step: 16,
        test_step: 16,
        counter: "rdi".to_string(),
    };
    (steps, vec![principal, tail])
}

fn stored(base: &str, index: &str) -> StoredLocation {
    StoredLocation {
        base: base.to_string(),
        index: index.to_string(),
        stride: 8,
    }
}

/// The ordering is a function of the decoded control flow, not of the phase
/// index: presenting the phases in the reverse order still derives
/// principal -> tail.
#[test]
fn the_sequential_order_is_derived_from_the_control_flow_not_the_index() {
    let (steps, phases) = sequential_x86_fixture();
    assert_eq!(
        order_phases(&steps, "x86", &phases),
        Ok(vec![0, 1]),
        "the principal loop exits into the tail"
    );
    let mut reversed = phases.clone();
    reversed.reverse();
    assert_eq!(
        order_phases(&steps, "x86", &reversed),
        Ok(vec![1, 0]),
        "the same decoded order is recovered from the swapped input"
    );
}

/// Two phases that the decoded control flow does not order (an unconditional
/// self-loop and a later, unreachable loop) are refused by name.
#[test]
fn a_sequential_order_the_control_flow_does_not_establish_is_refused() {
    let steps = addressed(&[
        (0x00, "nop", ""),
        (0x04, "jmp", "0x4"),
        (0x08, "nop", ""),
        (0x0c, "dec", "rdi"),
        (0x10, "jne", "0x0c"),
        (0x14, "ret", ""),
    ]);
    let phases = vec![
        SequentialPhase {
            index: 0,
            head_step: 0,
            tail_step: 1,
            test_step: 1,
            counter: "rcx".to_string(),
        },
        SequentialPhase {
            index: 1,
            head_step: 2,
            tail_step: 4,
            test_step: 4,
            counter: "rdi".to_string(),
        },
    ];
    assert_eq!(
        order_phases(&steps, "x86", &phases),
        Err(SequentialRefusal::OrderingNotEstablished {
            first: 0,
            second: 1,
        }),
        "a self-loop with no fall-through exit cannot precede the later loop"
    );
}

/// The positive composition: the principal accumulates into `r11`, the tail
/// consumes `r11@0`, the carry and the stored limb; the assembly orders,
/// composes and binds all three across the handoff.
#[test]
fn a_sequential_two_phase_handoff_is_composed_and_bound() {
    let (steps, phases) = sequential_x86_fixture();
    let assembly = assemble_sequential(Arch::X86, &steps, &phases)
        .expect("the disjoint phases compose with a checked interface");
    assert_eq!(assembly.order, vec![0, 1]);
    assert_eq!(assembly.handoffs.len(), 1);
    let handoff = &assembly.handoffs[0];
    assert_eq!((handoff.from, handoff.to), (0, 1));
    let find = |kind: BindingKind| {
        handoff
            .bindings
            .iter()
            .find(|binding| binding.kind == kind)
            .unwrap_or_else(|| panic!("a {kind:?} binding is present"))
    };
    let accumulator = find(BindingKind::Accumulator);
    assert_eq!(accumulator.producer, "r11");
    assert_eq!(accumulator.consumer, "r11@0");
    let carry = find(BindingKind::Carry);
    assert_eq!(carry.consumer, "c0");
    assert_eq!(carry.producer, "c3");
    assert_eq!(find(BindingKind::StoredLimb).width_bits, 64);
    // The per-phase relations are unchanged: the principal carries the typed
    // product channel; the tail is the stored-limb recurrence.
    assert!(assembly.phases[0].relation.contains("rax@0*r9@0"));
    assert_eq!(
        assembly.phases[1].relation,
        "mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0"
    );
}

/// A value the later phase reads at entry but the earlier phase never writes is
/// a named quantity-identity refusal.
#[test]
fn a_sequential_handoff_refuses_a_missing_accumulator() {
    let producer = PhaseBoundary {
        registers: vec!["rdx".to_string()],
        carry: Some("c3".to_string()),
        stored: Vec::new(),
        width_bits: 64,
    };
    let entry = PhaseEntry {
        values: vec![EntryValue {
            name: "r11@0".to_string(),
            register: "r11".to_string(),
        }],
        carry: None,
        stored: Vec::new(),
        width_bits: 64,
    };
    assert_eq!(
        check_interface(0, 1, &producer, &entry),
        Err(SequentialRefusal::MissingAccumulatorHandoff {
            phase: 1,
            consumer: "r11@0".to_string(),
        })
    );
}

/// A later phase that consumes a carry the earlier phase does not produce is an
/// unconstrained-carry refusal, not a free variable.
#[test]
fn a_sequential_handoff_refuses_an_unconstrained_carry() {
    let producer = PhaseBoundary {
        registers: vec!["r11".to_string()],
        carry: None,
        stored: Vec::new(),
        width_bits: 64,
    };
    let entry = PhaseEntry {
        values: vec![EntryValue {
            name: "r11@0".to_string(),
            register: "r11".to_string(),
        }],
        carry: Some("c0".to_string()),
        stored: Vec::new(),
        width_bits: 64,
    };
    assert_eq!(
        check_interface(0, 1, &producer, &entry),
        Err(SequentialRefusal::UnconstrainedCarry {
            phase: 1,
            consumer: "c0".to_string(),
        })
    );
}

/// The interface is checked for width and arity, and a stored limb must be the
/// same typed location on both sides.
#[test]
fn a_sequential_handoff_refuses_width_arity_and_stored_mismatches() {
    let base_producer = PhaseBoundary {
        registers: vec!["r11".to_string()],
        carry: Some("c3".to_string()),
        stored: vec![stored("rsi", "r10")],
        width_bits: 64,
    };
    // Width.
    let wide = PhaseBoundary {
        width_bits: 32,
        ..base_producer.clone()
    };
    let entry = PhaseEntry {
        values: vec![EntryValue {
            name: "r11@0".to_string(),
            register: "r11".to_string(),
        }],
        carry: Some("c0".to_string()),
        stored: vec![stored("rsi", "r10")],
        width_bits: 64,
    };
    assert!(matches!(
        check_interface(0, 1, &wide, &entry),
        Err(SequentialRefusal::WidthMismatch { .. })
    ));
    // Arity: two independent entry registers, one exported.
    let two_values = PhaseEntry {
        values: vec![
            EntryValue {
                name: "r11@0".to_string(),
                register: "r11".to_string(),
            },
            EntryValue {
                name: "rdx@0".to_string(),
                register: "rdx".to_string(),
            },
        ],
        ..entry.clone()
    };
    assert!(matches!(
        check_interface(0, 1, &base_producer, &two_values),
        Err(SequentialRefusal::ArityMismatch { .. })
    ));
    // Stored limb: the tail touches a different base.
    let other_stored = PhaseEntry {
        stored: vec![stored("rdi", "r10")],
        ..entry.clone()
    };
    assert_eq!(
        check_interface(0, 1, &base_producer, &other_stored),
        Err(SequentialRefusal::StoredLimbHandoff {
            phase: 1,
            address: "mem[rdi + r10*8]".to_string(),
        })
    );
    // The matched interface is accepted and binds all three quantities.
    let handoff =
        check_interface(0, 1, &base_producer, &entry).expect("the matching interface is accepted");
    assert_eq!(handoff.bindings.len(), 3);
}

// T11.89.22 follow-up: a plain `mov [addr], r` store and an earlier
// memory-source `adc r', [addr]` are verified as the same decoded cell, and the
// loaded word plus the stored value are relabelled to `mem@0`/`mem@1`, giving
// the summation a consecutive-version front.  A store to a different index is
// refused by name.
#[test]
fn the_stored_limb_store_and_load_expose_a_verified_front() {
    let (steps, _phases) = sequential_x86_fixture();
    let body = &steps[..10];
    let BodyComposition::Composed(composed) = compose_body(Arch::X86, body) else {
        panic!("the principal fixture body composes");
    };
    let front = expose_stored_limb_front(body, Arch::X86, &composed.relation)
        .expect("the store and the load name the same cell");
    assert_eq!(front.location, "mem[rsi+r10*8]");
    assert_eq!(front.loaded, "[rsi+r10*8]");
    assert!(front.stored.starts_with("rax@"), "{}", front.stored);
    // The relabelled pair carries opposite, non-zero coefficients: a front.
    let before = front
        .relation
        .coefficient(&Quantity::value("mem[rsi+r10*8]@0"))
        .expect("the loaded word is relabelled to @0");
    let after = front
        .relation
        .coefficient(&Quantity::value("mem[rsi+r10*8]@1"))
        .expect("the stored value is relabelled to @1");
    assert!(!before.is_zero() && !after.is_zero());
    assert!(before.add(after).is_zero(), "the versions cancel");

    // A store whose index differs from the load is not the same cell.
    let mut mismatched = steps.clone();
    mismatched[6].operands[0] = "[rsi+r11*8]".to_string();
    let mismatched_body = &mismatched[..10];
    let BodyComposition::Composed(mismatched_composed) = compose_body(Arch::X86, mismatched_body)
    else {
        panic!("the mismatched fixture body composes");
    };
    assert!(matches!(
        expose_stored_limb_front(mismatched_body, Arch::X86, &mismatched_composed.relation),
        Err(StoredLimbFrontRefusal::NoMatchingLoad { .. })
    ));
}

// T11.89.22 follow-up: the sequential two-phase `cmadd` route recognises the
// principal stored-limb correspondence (`mov [z+i],rax` and `adc r,[z+i]` name
// the same cell), relabels the load/store to `mem@0`/`mem@1`, sums *both* phase
// recurrences over their own decoded bounds, and emits the principal
// `ENSURES_WHILE_PADOWN_TAC` with the summed relation as its invariant (count
// `MIN p n - 1`).  The kernel run on that candidate leaves the exit obligation
// (tail + terminal join) as the residual.  Skips without the git-ignored
// `.bench` object/query.
#[test]
fn the_live_cmadd_route_sums_both_phases_through_the_verified_stored_limb_front() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let object = root.join(".bench/s2n-bignum/x86/generic/bignum_cmadd.o");
    let query = root.join(".bench/xcii449/cmadd.query");
    if !object.is_file() || !query.is_file() {
        return;
    }
    let out = std::env::temp_dir().join(format!(
        "tekmerion-xcii523-cmadd-{}.answer",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&out);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_emit_x86"))
        .arg("--object")
        .arg(&object)
        .arg("--query")
        .arg(&query)
        .args([
            "--task",
            "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT",
            "--mode",
            "answer",
            "--out",
        ])
        .arg(&out)
        .output()
        .expect("the emit_x86 binary runs");
    assert!(
        output.status.success(),
        "the cmadd answer path emits the principal loop induction: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer = std::fs::read_to_string(&out).expect("the emitted cmadd candidate was written");
    let _ = std::fs::remove_file(&out);
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    // The store and the load are verified as the same decoded cell.
    assert!(
        combined.contains(
            "reason=stored-limb-front location=mem[rsi+r10*8] loaded=qword ptr [rsi+r10*8] stored=rax@2"
        ),
        "{combined}"
    );
    // Both phases sum over their own decoded bounds.
    assert!(
        combined.contains("reason=sequential-summary index=0 counter=RCX")
            && combined.contains("reason=sequential-summary index=1 counter=RDI"),
        "{combined}"
    );
    assert!(
        combined.contains("reason=sequential-summed count=2 phases=[0:RCX:N0,1:RDI:N1]"),
        "{combined}"
    );
    assert!(
        combined.contains("reason=cmadd-principal-answer bytes="),
        "{combined}"
    );
    // The principal summary has the stored-limb front and the summed product.
    assert!(
        combined.contains("2 EXP 64*mem[rsi+r10*8]@N0")
            && combined.contains("nsum {k | k < N0} (\\k. (rax k * r9 k))"),
        "{combined}"
    );
    // The emitted script carries the principal loop induction with the summed
    // relation as its invariant (count `MIN p n - 1`).
    assert!(
        answer.contains("ENSURES_WHILE_PADOWN_TAC `MIN p n - 1` `0` `pc + 0x2d` `pc + 0x4e`"),
        "{answer}"
    );
    assert!(
        answer.contains("read RCX s = word i")
            && answer.contains("read R10 s = word (MIN p n - i)")
            && answer.contains(
                "bignum_from_memory (word z,p) s + 2 EXP (64 * (MIN p n - i)) * (val (read R11 s) + bitval (read CF s)) = d + c * nsum"
            ),
        "{answer}"
    );
    // T11.100.8: the principal carried accumulator is `val R11 + bitval CF` (the
    // true carry-in is split between R11 and CF across the preamble and each
    // body), and the test's ZF fact travels in the invariant's `q` conjunct so
    // the back edge can prove the decoded `jne` is taken.
    assert!(
        answer.contains("read ZF s <=> read RCX s = word 0"),
        "the principal invariant carries the test's ZF fact: {answer}"
    );
    // T11.100.8 follow-up: `mul %r9` clobbers RDX with the product high word, so
    // the invariant must not constrain `read RDX` (it is not preserved and the
    // initialisation residual fails on exactly that conjunct).
    assert!(
        !answer.contains("read RDX s = word c"),
        "the clobbered RDX must not be an invariant conjunct: {answer}"
    );
    // T11.91.4 / XCII.621-635: the principal `THENL` is [boundary;
    // initialisation; preservation; back-edge; exit].  The initialisation and
    // preservation premises are now closed (XCII.621-625), the back edge is
    // fail-closed and the exit route carries the tail induction last.
    assert!(
        answer.contains("THENL [ ASM_ARITH_TAC ; (fun g -> try\n  (ASM_CASES_TAC `p < n`"),
        "the principal initialisation is closed by the two-branch proof: {answer}"
    );
    assert!(
        answer.contains("CMADD_PBACK_FAIL"),
        "the principal back edge is fail-closed: {answer}"
    );
    assert!(
        answer.contains(
            "ALL_TAC g)) ;\n        SUBGOAL_THEN `2 <= p - MIN p n` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN\n ENSURES_WHILE_PADOWN_TAC `(p - MIN p n) - 1`"
        ),
        "the exit branch is the last premise: {answer}"
    );
    let pback = answer
        .find("CMADD_PBACK_FAIL")
        .expect("the principal back edge is present");
    let after_pback = &answer[pback..];
    assert!(
        after_pback.contains("ENSURES_WHILE_PADOWN_TAC `(p - MIN p n) - 1`")
            && after_pback.contains("CMADD_EXIT_ROUTE_REFUSED"),
        "the exit transformation follows the back edge: {answer}"
    );
    // The exit branch is the decoded tail loop induction over the remaining
    // `p - MIN p n` limbs, with the carried identity as its invariant.
    assert!(
        answer.contains("ENSURES_WHILE_PADOWN_TAC `(p - MIN p n) - 1` `0` `pc + 0x6b` `pc + 0x75`"),
        "{answer}"
    );
    assert!(
        answer.contains(
            "bignum_from_memory (word z,p) s + 2 EXP (64 * (p - i)) * bitval (read CF s) = d + c * a"
        ),
        "{answer}"
    );
    // Fail-closed: a refused route leaves the exit untouched and prints the
    // typed refusal rather than applying to an available slot.
    assert!(answer.contains("CMADD_EXIT_ROUTE_REFUSED"), "{answer}");
    // T11.91.5: the tail's own exit premise is the terminal stored-limb /
    // accumulator bridge, routed by identity to the *last* (exit) slot and
    // emitted inline from `DIVMOD_UNIQ` + `BIGNUM_FROM_MEMORY_BOUND` (both on
    // the sealed load path), not loaded from `CMADD_TERMINAL`.  It is wrapped
    // fail-closed, so a refused terminal reverts rather than misapplies.
    assert!(
        answer.contains("THENL [ ASM_ARITH_TAC ; (fun g -> try (\n  CMADD_MARK \"R2_START\""),
        "the tail initialisation and preservation are closed and the back edge is fourth: {answer}"
    );
    // XCII.632-634: the `MIN p n = 1` branch is closed by the exit-route split
    // and the single-branch capture tactic.
    assert!(
        answer.contains("ASM_CASES_TAC `MIN p n = 1` THENL [ (fun g -> try ("),
        "the `MIN p n = 1` case is closed: {answer}"
    );
    assert!(
        answer.contains("CMADD_M1_CAPTURE_TAC `p = 1`")
            && answer.contains("CMADD_M1_CAPTURE_TAC `n = 1`"),
        "the single-branch equality is captured: {answer}"
    );
    assert!(
        answer.contains("CMADD_TBACK_FAIL"),
        "the tail back edge is fail-closed: {answer}"
    );
    assert!(
        answer.contains("ALL_TAC g)) ; (fun g -> try (GHOST_INTRO_TAC"),
        "the terminal is the tail exit premise, after the back edge: {answer}"
    );
    assert!(answer.contains("CMADD_TERMINAL_FAIL"), "{answer}");
    assert!(answer.contains("MATCH_MP_TAC DIVMOD_UNIQ"), "{answer}");
    assert!(
        answer.contains("MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND"),
        "{answer}"
    );
    assert!(answer.contains("read R11 s = word 0"), "{answer}");
    assert!(
        answer.contains("read ZF s <=> (read RDI s = word 0)"),
        "{answer}"
    );
    // T11.95.14: the `jne` exit condition is `~read ZF s0`; `COND_CLAUSES`
    // only fires on a literal `F`, so the emitted script asserts the condition
    // atom itself equal to `F` (a bare positive `read ZF s0` would leave
    // `~T`, which the conditional resolver cannot reduce).
    assert!(
        answer.contains("SUBGOAL_THEN `~read ZF s0 <=> F` ASSUME_TAC"),
        "the exit branch condition is asserted in the form the resolver reduces: {answer}"
    );
    // T11.94.4: the precanon rewrite turns the pre-state `bignum_from_memory`
    // into `read (memory :> bytes ...)`; the `DIVMOD_UNIQ` identity must be
    // taken in the same atom form or `NUM_RING` + `ASM_REWRITE_TAC` leaves the
    // identity open.
    assert!(
        answer.contains("REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_MP_TAC (NUM_RING"),
        "the DIVMOD identity is aligned to the precanon bytes atom: {answer}"
    );
    // T11.95.14 follow-up: after the exit `adc`/`mov`, the only residual is the
    // definitional `read (memory :> bytes ...) = bignum_from_memory ...`;
    // `GSYM BIGNUM_FROM_MEMORY_BYTES` folds it back to reflexivity.
    assert!(
        answer.contains("ASM_REWRITE_TAC[lowdigits; highdigits; GSYM BIGNUM_FROM_MEMORY_BYTES]"),
        "the terminal closes the bytes/bignum equality: {answer}"
    );
    // The route tactic itself remains solver-free (`MESON` appears only in
    // the committed arithmetic lemma proof in the prelude, not in the route).
    let route_start = answer
        .find("(fun g ->\n  try\n    (W64_GEN_TAC")
        .expect("the emitted route tactic is present");
    let route_end = route_start
        + answer[route_start..]
            .find(") g\n  with e ->")
            .expect("the emitted route tactic terminates");
    assert_eq!(
        answer[route_start..route_end].matches("MESON").count(),
        0,
        "the emitted route tactic carries no MESON: {}",
        &answer[route_start..route_end]
    );
    // XCII.635: the production emitter reproduces the verified kernel-checked
    // artifact deterministically.
    assert_eq!(
        sha256_hex(answer.as_bytes()),
        "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4",
        "the emitted cmadd answer must match the sealed verified artifact"
    );
    assert_eq!(
        answer.len(),
        249701,
        "the original answer size is unchanged"
    );
}

// XCII.652: the cmadd route is gated on the parsed typed closure shape, not on
// a raw token in the query.  A statement that merely mentions `highdigits`, or
// whose typed closure is perturbed (mismatched expression, missing or non-order
// guard), must not enter the cmadd answer route.
#[test]
fn the_cmadd_route_refuses_a_token_only_or_perturbed_typed_closure() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let object = root.join(".bench/s2n-bignum/x86/generic/bignum_cmadd.o");
    let query = root.join(".bench/xcii449/cmadd.query");
    if !object.is_file() || !query.is_file() {
        return;
    }
    let base = std::fs::read_to_string(&query).expect("the cmadd query reads");
    let pid = std::process::id();
    let cases = [
        (
            "token-only",
            base.replace(
                "word(highdigits (d + val c * a) (val p))",
                "word(highdigits)",
            ),
            "conditional return",
        ),
        (
            "mismatched-expression",
            base.replace("highdigits (d + val c * a)", "highdigits (d + val c * b)"),
            "differs from the `lowdigits` value",
        ),
        (
            "missing-guard",
            base.replace("==> C_RETURN", "/\\ C_RETURN"),
            "not guarded",
        ),
        (
            "non-order-guard",
            base.replace("val n <= val p", "val p = val n"),
            "<=",
        ),
    ];
    for (name, text, expected_reason) in cases {
        assert_ne!(text, base, "perturbation {name} changed nothing");
        let qpath = std::env::temp_dir().join(format!("tekmerion-xcii652-{name}-{pid}.query"));
        let out = std::env::temp_dir().join(format!("tekmerion-xcii652-{name}-{pid}.answer"));
        let _ = std::fs::remove_file(&out);
        std::fs::write(&qpath, text).expect("the perturbed query is written");
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_emit_x86"))
            .arg("--object")
            .arg(&object)
            .arg("--query")
            .arg(&qpath)
            .args([
                "--task",
                "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT",
                "--mode",
                "answer",
                "--out",
            ])
            .arg(&out)
            .output()
            .expect("the emit_x86 binary runs");
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let _ = std::fs::remove_file(&qpath);
        let _ = std::fs::remove_file(&out);
        assert!(
            !output.status.success(),
            "{name}: a perturbed typed closure must be refused: {combined}"
        );
        assert!(
            !combined.contains("reason=cmadd-principal-answer"),
            "{name}: the cmadd principal answer route must not be entered: {combined}"
        );
        assert!(
            combined.contains("cmadd-shape-refused") && combined.contains(expected_reason),
            "{name}: the typed gate refusal reason is missing ({expected_reason:?}): {combined}"
        );
    }
}

// T11.107.1: the three free local register roles of the x86 cmadd route are
// decoded structurally from the loop plan and step stream (never from a task
// name or object path).  The five XCII.655 register permutations swap the
// index/accumulator/borrow roles among {R10, R11, RBX}; expected maps are the
// generator manifest's role_map entries.  Skips without the git-ignored
// `.bench` artifacts.
#[test]
fn the_cmadd_register_roles_decode_from_the_original_and_xcii655_permuted_objects() {
    use tekmerion::tools::arith_derive::{cmadd_register_roles, CmaddRegisterRoles};
    use tekmerion::tools::disasm::disassemble;

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let original = root.join(".bench/s2n-bignum/x86/generic/bignum_cmadd.o");
    let staged_dir = root.join(".bench/s2n-bignum/x86/generic");
    if !original.is_file() || !root.join(".bench/xcii655").is_dir() {
        eprintln!("skipping cmadd role decode: .bench cmadd/XCII.655 artifacts are absent");
        return;
    }
    let roles = |i: &str, h: &str, r: &str| CmaddRegisterRoles {
        i: i.to_string(),
        h: h.to_string(),
        r: r.to_string(),
    };
    let mut cases = vec![("original".to_string(), original, roles("R10", "R11", "RBX"))];
    let variants = [
        ("000", "R11", "R10", "RBX"),
        ("001", "RBX", "R10", "R11"),
        ("002", "RBX", "R11", "R10"),
        ("003", "R10", "RBX", "R11"),
        ("004", "R11", "RBX", "R10"),
    ];
    for (index, i, h, r) in variants {
        cases.push((
            format!("register_permutation_{index}"),
            staged_dir.join(format!(
                "bignum_cmadd_xcii655_register_permutation_{index}.o"
            )),
            roles(i, h, r),
        ));
    }
    for (name, path, expected) in cases {
        assert!(
            path.is_file(),
            "{name}: decoded cmadd object is missing: {}",
            path.display()
        );
        let steps = disassemble(&path, None, Some("x86"))
            .unwrap_or_else(|error| panic!("{name}: disassemble: {error}"));
        let plan = analyze_loop(&steps, "x86")
            .unwrap_or_else(|error| panic!("{name}: analyze_loop: {error}"))
            .unwrap_or_else(|| panic!("{name}: no loop plan decoded"));
        let decoded = cmadd_register_roles("x86", &plan, &steps)
            .unwrap_or_else(|error| panic!("{name}: register roles refused: {error}"));
        assert_eq!(
            decoded, expected,
            "{name}: decoded register tuple differs from the generator role_map"
        );
    }
}

// T11.107.2: canonical decoded order of the original cmadd object.
fn cmadd_original_order() -> tekmerion::tools::arith_derive::CmaddOrderRoles {
    tekmerion::tools::arith_derive::CmaddOrderRoles {
        preamble_load_rax: 8,
        preamble_mul: 9,
        preamble_add_mem: 10,
        preamble_mov_h: 11,
        preamble_mov_i: 12,
        preamble_dec_counter: 13,
        body_adc_h: 1,
        body_sbb: 2,
        body_load_rax: 3,
        body_mul: 4,
        body_sub_rdx: 5,
        body_add_rax_h: 6,
        body_store: 7,
        body_mov_h: 8,
        body_inc_i: 9,
        body_dec_counter: 10,
        body_len: 10,
        body_sub_pair_add: None,
    }
}

// T11.107.1: the structural decoder refuses an ambiguous or missing role, and
// the template expansion refuses missing, duplicated or fixed-ABI roles and a
// template missing a register placeholder.  The mutating branch uses the live
// original object when present; the role/template cases are synthetic.
#[test]
fn the_cmadd_register_roles_and_expansion_refuse_ambiguous_or_missing_roles() {
    use tekmerion::tools::arith_derive::{
        cmadd_register_roles, cmadd_route_tactic_from_repo, CmaddRegisterRoles, CmaddRoles,
        CmaddTacticParams,
    };
    use tekmerion::tools::disasm::disassemble;

    let good = CmaddRegisterRoles {
        i: "R10".to_string(),
        h: "R11".to_string(),
        r: "RBX".to_string(),
    };
    assert_eq!(good.validate(), Ok(()));
    let duplicate = CmaddRegisterRoles {
        i: "R10".to_string(),
        h: "R10".to_string(),
        r: "RBX".to_string(),
    };
    assert!(
        duplicate.validate().unwrap_err().contains("collide"),
        "duplicate free roles must be refused"
    );
    let missing = CmaddRegisterRoles {
        i: String::new(),
        h: "R11".to_string(),
        r: "RBX".to_string(),
    };
    assert!(
        missing.validate().unwrap_err().contains("empty"),
        "an empty role must be refused"
    );
    let fixed = CmaddRegisterRoles {
        i: "RCX".to_string(),
        h: "R11".to_string(),
        r: "RBX".to_string(),
    };
    assert!(
        fixed.validate().unwrap_err().contains("fixed ABI"),
        "a fixed-ABI register must be refused"
    );

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let statement = CmaddRoles {
        p: "p".to_string(),
        z: "z".to_string(),
        c: "c".to_string(),
        n: "n".to_string(),
        x: "x".to_string(),
        d: "d".to_string(),
        a: "a".to_string(),
    };
    let order = cmadd_original_order();
    let params = CmaddTacticParams {
        roles: &statement,
        registers: &good,
        exec: "CMADD_EXEC",
        principal_head: 0x2d,
        principal_test: 0x4e,
        tail_head: 0x6b,
        tail_test: 0x75,
        guard_target: 0x7e,
        code_span: 128,
        order: &order,
        normalizers: &[],
    };
    let expanded = cmadd_route_tactic_from_repo(root, &params)
        .expect("the committed template expands with valid roles");
    assert!(!expanded.contains("@@CMADD_"), "all placeholders expanded");
    assert!(expanded.contains("SUBGOAL_THEN `read R10 s0 = word p`"));
    assert!(expanded.contains("val (read R11 s0) + bitval"));
    let bad_params = CmaddTacticParams {
        registers: &duplicate,
        ..params
    };
    let err = cmadd_route_tactic_from_repo(root, &bad_params)
        .expect_err("duplicate roles must refuse template expansion");
    assert!(err.contains("collide"), "unexpected refusal: {err}");

    let scratch = std::env::temp_dir().join(format!(
        "tekmerion-xcii661-missing-placeholder-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(scratch.join("tools")).expect("scratch tools dir");
    let template = std::fs::read_to_string(root.join("tools/cmadd_tactic_template.ml"))
        .expect("the committed template reads");
    let without_i = template.replace("@@CMADD_I@@", "R10");
    assert_ne!(without_i, template);
    std::fs::write(scratch.join("tools/cmadd_tactic_template.ml"), without_i)
        .expect("scratch template writes");
    let err = cmadd_route_tactic_from_repo(&scratch, &params)
        .expect_err("a template missing a register placeholder must refuse");
    assert!(
        err.contains("missing placeholder @@CMADD_I@@"),
        "unexpected refusal: {err}"
    );
    let _ = std::fs::remove_dir_all(&scratch);

    let original = root.join(".bench/s2n-bignum/x86/generic/bignum_cmadd.o");
    if !original.is_file() {
        eprintln!("skipping mutated-step role refusal: .bench original object is absent");
        return;
    }
    let steps = disassemble(&original, None, Some("x86")).expect("original object disassembles");
    let plan = analyze_loop(&steps, "x86")
        .expect("original loop plan decodes")
        .expect("original has a loop");
    let mut broken = steps.clone();
    let sbb = broken
        .iter_mut()
        .find(|step| step.mnemonic == "sbb")
        .expect("the original principal loop has an sbb");
    sbb.operands[1] = "r11".to_string();
    let err = cmadd_register_roles("x86", &plan, &broken)
        .expect_err("a non-self sbb must not identify a borrow temporary");
    assert!(
        err.contains("sbb r, r") || err.contains("borrow"),
        "unexpected refusal: {err}"
    );
}

// T11.107.1: the XCII.655 register-permuted objects emit answers that use the
// variant's own decoded i/h/r register names in the role-specific template
// positions, not the original hard-coded local registers.  Skips without the
// git-ignored `.bench/xcii655` artifacts.
#[test]
fn xcii655_cmadd_register_permutations_emit_with_their_decoded_roles() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    if !root.join(".bench/xcii655").is_dir() {
        eprintln!("skipping XCII.655 cmadd emission: .bench/xcii655 artifacts are absent");
        return;
    }
    let pid = std::process::id();
    let cases = [
        ("000", "R11", "R10", "RBX"),
        ("001", "RBX", "R10", "R11"),
        ("002", "RBX", "R11", "R10"),
        ("003", "R10", "RBX", "R11"),
        ("004", "R11", "RBX", "R10"),
    ];
    for (index, i, h, r) in cases {
        let object = root.join(format!(
            ".bench/s2n-bignum/x86/generic/bignum_cmadd_xcii655_register_permutation_{index}.o"
        ));
        let query = root.join(format!(
            ".bench/xcii655/query/register_permutation_{index}.query"
        ));
        assert!(
            object.is_file(),
            "missing variant object {}",
            object.display()
        );
        assert!(query.is_file(), "missing variant query {}", query.display());
        let out = std::env::temp_dir().join(format!("tekmerion-xcii661-reg-{index}-{pid}.answer"));
        let _ = std::fs::remove_file(&out);
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_emit_x86"))
            .arg("--task")
            .arg("x86.bignum_cmadd.BIGNUM_CMADD_CORRECT")
            .arg("--query")
            .arg(&query)
            .arg("--object")
            .arg(&object)
            .args(["--mode", "answer", "--out"])
            .arg(&out)
            .output()
            .expect("the emit_x86 binary runs");
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.status.success(),
            "variant {index}: emitter failed: {combined}"
        );
        assert!(
            combined.contains("reason=cmadd-principal-answer bytes="),
            "variant {index}: this is not an answer-mode emission"
        );
        let answer = std::fs::read_to_string(&out).expect("the variant answer was written");
        let _ = std::fs::remove_file(&out);
        assert!(
            !answer.contains("@@CMADD_"),
            "variant {index}: placeholder remains"
        );
        assert_ne!(
            sha256_hex(answer.as_bytes()),
            "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4",
            "variant {index}: the answer must not be the original hard-coded answer"
        );
        assert!(
            answer.contains(&format!("SUBGOAL_THEN `read {i} s0 = word p` ASSUME_TAC")),
            "variant {index}: the decoded index register {i} is not in the index role"
        );
        assert!(
            answer.contains(&format!("(val (read {h} s0) + bitval (read CF s0))")),
            "variant {index}: the decoded accumulator {h} is not in the h role"
        );
        assert!(
            answer.contains(&format!("read {r} s4 = word_neg")),
            "variant {index}: the decoded borrow temporary {r} is not in the r role"
        );
        let expected_span: usize = if index == "000" { 128 } else { 127 };
        if expected_span == 128 {
            assert!(
                answer.contains(" CMADD_NO_BOUND) THEN") && !answer.contains("CMADD_NO_BOUND_SPAN"),
                "variant {index}: the 128-byte route must use the committed bound lemma"
            );
        } else {
            assert!(
                answer.contains("let CMADD_NO_BOUND_SPAN = prove\n"),
                "variant {index}: the span-specific bound helper is missing"
            );
            assert!(
                answer.contains(&format!(
                    "nonoverlapping_modulo (2 EXP 64) (pc,{expected_span}) (z,8 * p)"
                )),
                "variant {index}: the helper does not carry the decoded code span"
            );
            assert!(
                answer.contains(" CMADD_NO_BOUND_SPAN) THEN")
                    && !answer.contains(" CMADD_NO_BOUND) THEN"),
                "variant {index}: the tactic must call the span-specific bound lemma"
            );
        }
        if i != "R10" {
            assert!(
                !answer.contains("SUBGOAL_THEN `read R10 s0 = word p` ASSUME_TAC"),
                "variant {index}: stale hard-coded index R10 remains"
            );
        }
        if h != "R11" {
            assert!(
                !answer.contains("(val (read R11 s0) + bitval (read CF s0))"),
                "variant {index}: stale hard-coded accumulator R11 remains"
            );
        }
        if r != "RBX" {
            assert!(
                !answer.contains("read RBX s4 = word_neg"),
                "variant {index}: stale hard-coded borrow temporary RBX remains"
            );
        }
    }
}

// T11.107.4: decoded-order and zeroing-idiom handling for the cmadd route.
// The instruction-order roles are derived from the decoded steps (not a fixed
// state index), both `xor h,h` and `mov h,0` decode to the same ZeroH role,
// the route template expands identically for canonical order and relocates its
// checkpoints for reordered schedules, and unsupported orders fail closed.
#[test]
fn xcii663_cmadd_order_roles_decode_zeroing_and_reordered_objects() {
    use tekmerion::tools::arith_derive::{
        cmadd_order_roles, cmadd_register_roles, cmadd_route_tactic_from_repo, CmaddRegisterRoles,
        CmaddRoles, CmaddTacticParams,
    };
    use tekmerion::tools::disasm::disassemble;

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let original = root.join(".bench/s2n-bignum/x86/generic/bignum_cmadd.o");
    if !original.is_file() || !root.join(".bench/xcii655").is_dir() {
        eprintln!("skipping cmadd order decode: .bench cmadd/XCII.655 artifacts are absent");
        return;
    }
    let staged_dir = root.join(".bench/s2n-bignum/x86/generic");
    let registers = CmaddRegisterRoles {
        i: "R10".to_string(),
        h: "R11".to_string(),
        r: "RBX".to_string(),
    };
    let decode = |path: &std::path::Path| -> (
        Vec<tekmerion::tools::derive::Step>,
        tekmerion::tools::emit::shape::LoopPlan,
    ) {
        let steps = disassemble(path, None, Some("x86"))
            .unwrap_or_else(|error| panic!("disassemble {}: {error}", path.display()));
        let plan = analyze_loop(&steps, "x86")
            .unwrap_or_else(|error| panic!("analyze_loop {}: {error}", path.display()))
            .unwrap_or_else(|| panic!("no loop plan in {}", path.display()));
        (steps, plan)
    };

    let (original_steps, original_plan) = decode(&original);
    let original_roles = cmadd_register_roles("x86", &original_plan, &original_steps)
        .expect("original register roles decode");
    assert_eq!(original_roles, registers);
    assert_eq!(
        cmadd_order_roles("x86", &original_plan, &original_steps, &original_roles)
            .expect("original order decodes"),
        cmadd_original_order()
    );
    assert_eq!(
        original_steps[4].mnemonic, "xor",
        "the original preamble clears h with xor h,h"
    );

    let substitution = staged_dir.join("bignum_cmadd_xcii655_instruction_substitution_000.o");
    let (sub_steps, sub_plan) = decode(&substitution);
    let sub_roles = cmadd_register_roles("x86", &sub_plan, &sub_steps)
        .expect("substitution register roles decode");
    assert_eq!(
        cmadd_order_roles("x86", &sub_plan, &sub_steps, &sub_roles)
            .expect("the mov h,0 zeroing idiom is accepted"),
        cmadd_original_order()
    );
    assert_eq!(
        sub_steps[4].mnemonic, "mov",
        "the substituted preamble clears h with mov h,0"
    );

    type Adjust = fn(&mut tekmerion::tools::arith_derive::CmaddOrderRoles);
    let schedule_cases: [(&str, Adjust); 12] = [
        ("000", |o| {
            o.body_mov_h = 10;
            o.body_inc_i = 8;
            o.body_dec_counter = 9;
        }),
        ("001", |_| {}),
        ("002", |o| {
            o.preamble_mov_i = 11;
            o.preamble_dec_counter = 12;
            o.preamble_mov_h = 13;
        }),
        ("003", |o| {
            o.body_load_rax = 2;
            o.body_sbb = 3;
        }),
        ("004", |o| {
            o.preamble_mov_i = 10;
            o.preamble_add_mem = 11;
            o.preamble_mov_h = 12;
        }),
        ("005", |o| {
            o.body_inc_i = 8;
            o.body_mov_h = 9;
        }),
        ("006", |o| {
            o.body_mov_h = 7;
            o.body_store = 8;
        }),
        ("007", |o| {
            o.preamble_mov_h = 10;
            o.preamble_mov_i = 11;
            o.preamble_add_mem = 12;
        }),
        ("008", |o| {
            o.preamble_dec_counter = 11;
            o.preamble_mov_h = 12;
            o.preamble_mov_i = 13;
        }),
        ("009", |o| {
            o.preamble_load_rax = 7;
        }),
        ("010", |o| {
            o.preamble_mov_h = 10;
            o.preamble_add_mem = 11;
            o.preamble_mov_i = 12;
        }),
        ("011", |_| {}),
    ];
    for (index, adjust) in schedule_cases {
        let path = staged_dir.join(format!(
            "bignum_cmadd_xcii655_schedule_reordering_{index}.o"
        ));
        let (steps, plan) = decode(&path);
        let roles = cmadd_register_roles("x86", &plan, &steps)
            .unwrap_or_else(|error| panic!("variant {index}: register roles: {error}"));
        assert_eq!(roles, registers, "variant {index}: register roles");
        let decoded = cmadd_order_roles("x86", &plan, &steps, &roles)
            .unwrap_or_else(|error| panic!("variant {index}: order roles: {error}"));
        let mut expected = cmadd_original_order();
        adjust(&mut expected);
        assert_eq!(decoded, expected, "variant {index}: decoded order roles");
    }

    let statement = CmaddRoles {
        p: "p".to_string(),
        z: "z".to_string(),
        c: "c".to_string(),
        n: "n".to_string(),
        x: "x".to_string(),
        d: "d".to_string(),
        a: "a".to_string(),
    };
    fn params_for<'a>(
        statement: &'a CmaddRoles,
        registers: &'a CmaddRegisterRoles,
        order: &'a tekmerion::tools::arith_derive::CmaddOrderRoles,
    ) -> CmaddTacticParams<'a> {
        CmaddTacticParams {
            roles: statement,
            registers,
            exec: "CMADD_EXEC",
            principal_head: 0x2d,
            principal_test: 0x4e,
            tail_head: 0x6b,
            tail_test: 0x75,
            guard_target: 0x7e,
            code_span: 128,
            order,
            normalizers: &[],
        }
    }
    let original_order = cmadd_original_order();
    let canonical =
        cmadd_route_tactic_from_repo(root, &params_for(&statement, &registers, &original_order))
            .expect("canonical order expands");
    assert!(
        canonical.contains("CMADD_DBG_GOALS \"ZF_R0\" (ASM_REWRITE_TAC[])")
            && canonical.contains("read ZF q13")
            && canonical.contains("let rax3 = eq `read RAX s3 = read (memory :> bytes64")
            && canonical.contains(")) s2` in"),
        "the canonical order keeps the original checkpoints and empty M1 rewrite list"
    );
    let mut order_002 = original_order.clone();
    order_002.preamble_mov_i = 11;
    order_002.preamble_dec_counter = 12;
    order_002.preamble_mov_h = 13;
    let expanded_002 =
        cmadd_route_tactic_from_repo(root, &params_for(&statement, &registers, &order_002))
            .expect("reordered dec expands");
    assert!(
        expanded_002.contains("read ZF q12")
            && expanded_002
                .contains("ASM_REWRITE_TAC[VAL_WORD_0; WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_1]")
            && !expanded_002.contains("@@CMADD_"),
        "the moved decrement uses its decoded ZF state and M1 eval lemmas"
    );
    let mut order_003 = original_order.clone();
    order_003.body_load_rax = 2;
    order_003.body_sbb = 3;
    let expanded_003 =
        cmadd_route_tactic_from_repo(root, &params_for(&statement, &registers, &order_003))
            .expect("reordered body load expands");
    assert!(
        expanded_003.contains(
            "let rax3 = eq `read RAX s3 = read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s1` in"
        ),
        "the body load provenance is anchored at the decoded mul input state"
    );

    let mut bad = original_steps.clone();
    bad.swap(9, 10);
    let err = cmadd_order_roles("x86", &original_plan, &bad, &original_roles)
        .expect_err("an add-memory before step 10 must refuse");
    assert!(
        err.contains("before the fixed memory-preservation checkpoint"),
        "unexpected refusal: {err}"
    );
    let mut bad_body = original_steps.clone();
    bad_body.swap(19, 20);
    let err = cmadd_order_roles("x86", &original_plan, &bad_body, &original_roles)
        .expect_err("a body with add before sub must refuse");
    assert!(
        err.contains("body order cannot be justified"),
        "unexpected refusal: {err}"
    );

    let query = root.join(".bench/xcii522/cmadd.statement.txt");
    if query.is_file() {
        let out = std::env::temp_dir().join(format!(
            "tekmerion-xcii663-original-{}.answer",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&out);
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_emit_x86"))
            .arg("--task")
            .arg("x86.bignum_cmadd.BIGNUM_CMADD_CORRECT")
            .arg("--query")
            .arg(&query)
            .arg("--object")
            .arg(&original)
            .args(["--mode", "answer", "--out"])
            .arg(&out)
            .output()
            .expect("the emit_x86 binary runs");
        assert!(
            output.status.success(),
            "the original object still emits: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let answer = std::fs::read_to_string(&out).expect("the original answer was written");
        let _ = std::fs::remove_file(&out);
        assert_eq!(
            sha256_hex(answer.as_bytes()),
            "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4",
            "the original answer must stay byte-identical"
        );
        assert_eq!(
            answer.len(),
            249701,
            "the original answer size is unchanged"
        );
    }
}

// T11.107.5: when a schedule reordering moves the principal `adc` away from the
// first body step, the destination-limb memory component is preserved across
// the preceding steps and stale reads are normalized to `s0`; canonical and
// `adc`-first schedules keep the original batched stepping bytes.
#[test]
fn xcii665_cmadd_late_adc_preserves_destination_limb_steps() {
    use tekmerion::tools::arith_derive::{
        cmadd_route_tactic_from_repo, CmaddRegisterRoles, CmaddRoles, CmaddTacticParams,
    };

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let statement = CmaddRoles {
        p: "p".to_string(),
        z: "z".to_string(),
        c: "c".to_string(),
        n: "n".to_string(),
        x: "x".to_string(),
        d: "d".to_string(),
        a: "a".to_string(),
    };
    let registers = CmaddRegisterRoles {
        i: "R10".to_string(),
        h: "R11".to_string(),
        r: "RBX".to_string(),
    };
    let params_for = |order| CmaddTacticParams {
        roles: &statement,
        registers: &registers,
        exec: "CMADD_EXEC",
        principal_head: 0x2d,
        principal_test: 0x4e,
        tail_head: 0x6b,
        tail_test: 0x75,
        guard_target: 0x7e,
        code_span: 128,
        order,
        normalizers: &[],
    };

    let canonical_order = cmadd_original_order();
    let canonical =
        cmadd_route_tactic_from_repo(root, &params_for(&canonical_order)).expect("canonical");
    assert!(
        canonical.contains("X86_VSTEPS_KEEP_TAC CMADD_EXEC CMADD_REGS (1--10) THEN")
            && !canonical.contains("RULE_ASSUM_TAC rule")
            && !canonical.contains(
                "X86_STEP_KEEP_TAC CMADD_EXEC \"s1\" (CMADD_REGS @ [`(memory :> bytes64 (word_add (word z)"
            )
    );

    let mut load_before_adc = canonical_order.clone();
    load_before_adc.body_load_rax = 1;
    load_before_adc.body_adc_h = 2;
    load_before_adc.body_sbb = 3;
    let expanded = cmadd_route_tactic_from_repo(root, &params_for(&load_before_adc))
        .expect("late-adc body expands");
    assert!(
        expanded.contains(
            "X86_STEP_KEEP_TAC CMADD_EXEC \"s1\" (CMADD_REGS @ [`(memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1))))))`]) THEN"
        ) && expanded.contains("X86_STEP_KEEP_TAC CMADD_EXEC \"s2\" CMADD_REGS THEN")
            && expanded.contains("RULE_ASSUM_TAC rule THEN CONV_TAC (REWRITE_CONV rules)")
            && !expanded.contains("@@CMADD_")
    );

    let mut load_with_adc_first = canonical_order.clone();
    load_with_adc_first.body_load_rax = 2;
    load_with_adc_first.body_sbb = 3;
    let expanded_first = cmadd_route_tactic_from_repo(root, &params_for(&load_with_adc_first))
        .expect("adc-first reorder expands");
    assert!(
        expanded_first.contains("X86_VSTEPS_KEEP_TAC CMADD_EXEC CMADD_REGS (1--10) THEN")
            && !expanded_first.contains("RULE_ASSUM_TAC rule")
            && !expanded_first.contains(
                "X86_STEP_KEEP_TAC CMADD_EXEC \"s1\" (CMADD_REGS @ [`(memory :> bytes64 (word_add (word z)"
            )
    );
}

// T11.107.3: the cmadd nonoverlapping code-span bound follows the decoded
// statement span (`Spec.code_bytes`).  The original 128-byte path keeps the
// committed `CMADD_NO_BOUND` lemma and emits no helper phrase; a smaller span
// swaps in a proved span-specific `CMADD_NO_BOUND_SPAN` helper; zero and absurd
// spans fail closed.
#[test]
fn the_cmadd_code_span_bound_follows_the_decoded_statement_span() {
    use tekmerion::tools::arith_derive::{
        cmadd_assembled_answer_from_repo, cmadd_route_tactic_from_repo, cmadd_span_bound_lemma,
        CmaddRegisterRoles, CmaddRoles, CmaddTacticParams, CMADD_MAX_CODE_SPAN,
    };

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let statement = CmaddRoles {
        p: "p".to_string(),
        z: "z".to_string(),
        c: "c".to_string(),
        n: "n".to_string(),
        x: "x".to_string(),
        d: "d".to_string(),
        a: "a".to_string(),
    };
    let registers = CmaddRegisterRoles {
        i: "R10".to_string(),
        h: "R11".to_string(),
        r: "RBX".to_string(),
    };
    let order = cmadd_original_order();
    let params_128 = CmaddTacticParams {
        roles: &statement,
        registers: &registers,
        exec: "CMADD_EXEC",
        principal_head: 0x2d,
        principal_test: 0x4e,
        tail_head: 0x6b,
        tail_test: 0x75,
        guard_target: 0x7e,
        code_span: 128,
        order: &order,
        normalizers: &[],
    };
    let params_127 = CmaddTacticParams {
        code_span: 127,
        ..params_128
    };

    let expanded_128 = cmadd_route_tactic_from_repo(root, &params_128)
        .expect("the 128-byte template expansion succeeds");
    assert!(
        expanded_128.contains(" CMADD_NO_BOUND) THEN")
            && !expanded_128.contains("CMADD_NO_BOUND_SPAN"),
        "the 128-byte expansion must keep the committed bounds lemma"
    );
    assert!(
        expanded_128.contains("read RIP s10 = word (pc + 78)")
            && expanded_128.contains("read RIP s3 = word (pc + 117)"),
        "the original test offsets expand to the same decimal numerals"
    );
    let shifted_params = CmaddTacticParams {
        principal_test: 0x4d,
        tail_test: 0x74,
        ..params_128
    };
    let shifted_expanded =
        cmadd_route_tactic_from_repo(root, &shifted_params).expect("shifted test offsets expand");
    assert!(
        shifted_expanded.contains("read RIP s10 = word (pc + 77)")
            && shifted_expanded.contains("read RIP s3 = word (pc + 116)")
            && !shifted_expanded.contains("read RIP s10 = word (pc + 78)")
            && !shifted_expanded.contains("read RIP s3 = word (pc + 117)"),
        "the two RIP checkpoints must follow the decoded test offsets"
    );
    let expanded_127 = cmadd_route_tactic_from_repo(root, &params_127)
        .expect("the 127-byte template expansion succeeds");
    assert!(
        expanded_127.contains(" CMADD_NO_BOUND_SPAN) THEN")
            && !expanded_127.contains(" CMADD_NO_BOUND) THEN")
            && !expanded_127.contains("@@CMADD_"),
        "the 127-byte expansion must call the span-specific bounds lemma"
    );

    let helper = cmadd_span_bound_lemma(127).expect("the 127-byte helper is generated");
    assert!(helper.starts_with("let CMADD_NO_BOUND_SPAN = prove\n ("));
    assert!(helper.contains("nonoverlapping_modulo (2 EXP 64) (pc,127) (z,8 * p)"));
    assert!(helper.contains("SUBGOAL_THEN `127 + 8 * p <= 2 EXP 64`"));
    assert!(helper.contains("[`2 EXP 64`; `pc:num`; `127`; `z:num`; `8 * p`]"));
    assert!(helper.contains("NONOVERLAPPING_IMP_SMALL_2"));
    assert!(helper.ends_with("]) in\n"));

    let assembled_128 = cmadd_assembled_answer_from_repo(root, &statement, &expanded_128, 128)
        .expect("the 128-byte answer assembles");
    assert!(
        !assembled_128.contains("CMADD_NO_BOUND_SPAN"),
        "the 128-byte answer must not emit the span helper"
    );
    let assembled_127 = cmadd_assembled_answer_from_repo(root, &statement, &expanded_127, 127)
        .expect("the 127-byte answer assembles");
    assert!(
        assembled_127.contains(&helper),
        "the 127-byte answer must carry the proved span helper in the outer let chain"
    );
    assert!(
        assembled_127.contains("nonoverlapping_modulo (2 EXP 64) (pc,127) (z,8 * p)")
            && !assembled_127.contains(" CMADD_NO_BOUND) THEN"),
        "the 127-byte answer must use the span-specific bound"
    );
    assert_eq!(
        assembled_127.len(),
        assembled_128.len() + 12 * "CMADD_NO_BOUND_SPAN".len() - 12 * "CMADD_NO_BOUND".len()
            + helper.len(),
        "the helper is the only added fragment beyond the bound-name substitution"
    );

    for (span, expected) in [
        (0usize, "code span is zero"),
        (CMADD_MAX_CODE_SPAN + 1, "exceeds the accepted maximum"),
    ] {
        let bad_params = CmaddTacticParams {
            code_span: span,
            ..params_128
        };
        let err = cmadd_route_tactic_from_repo(root, &bad_params)
            .expect_err("an invalid code span must refuse template expansion");
        assert!(
            err.contains(expected),
            "unexpected refusal for {span}: {err}"
        );
        let err = cmadd_assembled_answer_from_repo(root, &statement, &expanded_128, span)
            .expect_err("an invalid code span must refuse answer assembly");
        assert!(
            err.contains(expected),
            "unexpected assembly refusal for {span}: {err}"
        );
        let err = cmadd_span_bound_lemma(span)
            .expect_err("an invalid code span must refuse helper generation");
        assert!(
            err.contains(expected),
            "unexpected helper refusal for {span}: {err}"
        );
    }
    let err = cmadd_assembled_answer_from_repo(root, &statement, &expanded_128, 127)
        .expect_err("a span-128 tactic must not be assembled as span 127");
    assert!(err.contains("does not match"), "unexpected refusal: {err}");
    let err = cmadd_assembled_answer_from_repo(root, &statement, &expanded_127, 128)
        .expect_err("a span-127 tactic must not be assembled as span 128");
    assert!(err.contains("does not match"), "unexpected refusal: {err}");
}

// T11.108.3 / XCII.689: the typed construction operators compose the
// committed verified cmadd answer byte for byte from the unchanged route
// template, unchanged outer library, typed m1 primitives and typed assembly.
#[test]
fn the_typed_cmadd_operators_reproduce_the_committed_answer() {
    use tekmerion::tools::arith_derive::{
        cmadd_assembled_answer_from_repo, cmadd_m1_library, cmadd_route_tactic_from_repo,
        CmaddRegisterRoles, CmaddRoles, CmaddTacticParams,
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let statement = CmaddRoles {
        p: "p".to_string(),
        z: "z".to_string(),
        c: "c".to_string(),
        n: "n".to_string(),
        x: "x".to_string(),
        d: "d".to_string(),
        a: "a".to_string(),
    };
    let registers = CmaddRegisterRoles {
        i: "R10".to_string(),
        h: "R11".to_string(),
        r: "RBX".to_string(),
    };
    let order = cmadd_original_order();
    let params = CmaddTacticParams {
        roles: &statement,
        registers: &registers,
        exec: "BIGNUM_CMADD_EXEC",
        principal_head: 0x2d,
        principal_test: 0x4e,
        tail_head: 0x6b,
        tail_test: 0x75,
        guard_target: 0x7b,
        code_span: 128,
        order: &order,
        normalizers: &[],
    };
    let expanded = cmadd_route_tactic_from_repo(root, &params)
        .expect("the committed template expands with canonical roles");
    let assembled = cmadd_assembled_answer_from_repo(root, &statement, &expanded, 128)
        .expect("the typed operators assemble the answer");
    let committed = std::fs::read(root.join(
        "research/axis-a/observations/\
         x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed",
    ))
    .expect("the committed cmadd answer reads");
    assert_eq!(
        assembled.as_bytes(),
        committed.as_slice(),
        "the typed assembly must reproduce the committed answer byte for byte"
    );
    assert_eq!(assembled.len(), 249701);
    assert_eq!(
        sha256_hex(assembled.as_bytes()),
        "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4"
    );
    let m1 = cmadd_m1_library().expect("the typed m1 library composes");
    assert_eq!(m1.len(), 5700);
    assert_eq!(
        sha256_hex(m1.as_bytes()),
        "e5a980eb13ace846c835a2106b2a5ba0f6ef5fda2c5c9857594174be378ee958"
    );
    assert!(assembled.contains(&m1));
    assert!(!assembled.contains("@@CMADD_"));

    let err = cmadd_assembled_answer_from_repo(
        root,
        &statement,
        "TACTIC @@CMADD_LEFT@@ CMADD_NO_BOUND)",
        128,
    )
    .expect_err("an unexpanded placeholder must refuse assembly");
    assert!(err.contains("unexpanded placeholder"), "{err}");
    let err = cmadd_assembled_answer_from_repo(root, &statement, &expanded, 127)
        .expect_err("a span-128 tactic must not assemble as span 127");
    assert!(err.contains("does not match"), "{err}");
}

// XCII.692: the kept-read frame is derived from the decoded roles and decoded
// instruction operands/effects.  The original roles reproduce the committed
// answer byte for byte; widened roles using R12-R15 widen the frame generically;
// missing role registers and unsupported registers fail closed.
#[test]
fn the_cmadd_kept_read_frame_is_derived_and_widens_for_r12_r15() {
    use tekmerion::tools::arith_derive::{
        cmadd_assembled_answer_from_repo, cmadd_assembled_answer_with_frame_from_repo,
        cmadd_register_roles, cmadd_route_tactic_from_repo, CmaddKeptReadFrame, CmaddRegisterRoles,
        CmaddRoles, CmaddTacticParams,
    };
    use tekmerion::tools::disasm::disassemble;

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let statement = CmaddRoles {
        p: "p".to_string(),
        z: "z".to_string(),
        c: "c".to_string(),
        n: "n".to_string(),
        x: "x".to_string(),
        d: "d".to_string(),
        a: "a".to_string(),
    };
    let order = cmadd_original_order();
    let registers = CmaddRegisterRoles {
        i: "R10".to_string(),
        h: "R11".to_string(),
        r: "RBX".to_string(),
    };
    let original = root.join(".bench/s2n-bignum/x86/generic/bignum_cmadd.o");
    let frame = if original.is_file() {
        let steps = disassemble(&original, None, Some("x86")).expect("original disassembles");
        let plan = analyze_loop(&steps, "x86")
            .expect("original loop plan decodes")
            .expect("original has a loop");
        let decoded = cmadd_register_roles("x86", &plan, &steps).expect("original roles decode");
        assert_eq!(decoded, registers);
        let frame = CmaddKeptReadFrame::from_decoded(&decoded, &steps)
            .expect("original typed frame decodes");
        assert_eq!(
            frame.render_definition().unwrap(),
            "let CMADD_REGS = [`RAX`; `RBX`; `RCX`; `RDX`; `RDI`; `RSI`; `R8`; `R9`; `R10`; `R11`; `CF`; `ZF`];;"
        );
        frame
    } else {
        eprintln!("using synthetic original frame: .bench original object is absent");
        CmaddKeptReadFrame::new(&[
            "RAX", "RBX", "RCX", "RDX", "RDI", "RSI", "R8", "R9", "R10", "R11",
        ])
        .expect("synthetic original frame")
    };
    let params = CmaddTacticParams {
        roles: &statement,
        registers: &registers,
        exec: "BIGNUM_CMADD_EXEC",
        principal_head: 0x2d,
        principal_test: 0x4e,
        tail_head: 0x6b,
        tail_test: 0x75,
        guard_target: 0x7b,
        code_span: 128,
        order: &order,
        normalizers: &[],
    };
    let expanded = cmadd_route_tactic_from_repo(root, &params)
        .expect("the committed template expands with original roles");
    let assembled = cmadd_assembled_answer_with_frame_from_repo(
        root, &statement, &registers, &frame, &expanded, 128,
    )
    .expect("the typed frame assembles the original answer");
    assert_eq!(assembled.len(), 249701);
    assert_eq!(
        sha256_hex(assembled.as_bytes()),
        "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4"
    );
    assert!(assembled.contains(
        "let CMADD_REGS = [`RAX`; `RBX`; `RCX`; `RDX`; `RDI`; `RSI`; `R8`; `R9`; `R10`; `R11`; `CF`; `ZF`] in"
    ));

    // The compatibility 4-argument assembly derives the same frame from the
    // expanded tactic and stays byte-identical for the original roles.
    let legacy = cmadd_assembled_answer_from_repo(root, &statement, &expanded, 128)
        .expect("the compatibility assembly succeeds");
    assert_eq!(legacy.as_bytes(), assembled.as_bytes());

    // A widened assignment using R13 updates the frame from the typed roles;
    // the template itself already binds the role registers.  The frame must
    // include every role register and refuse a frame that omits one.
    let widened_registers = CmaddRegisterRoles {
        i: "R10".to_string(),
        h: "R13".to_string(),
        r: "R11".to_string(),
    };
    let widened_params = CmaddTacticParams {
        registers: &widened_registers,
        ..params
    };
    let widened_tactic = cmadd_route_tactic_from_repo(root, &widened_params)
        .expect("the template expands with a widened assignment");
    assert!(widened_tactic.contains("read R13 s0"));
    let widened_frame = CmaddKeptReadFrame::new(&[
        "RAX", "RCX", "RDX", "RDI", "RSI", "R8", "R9", "R10", "R11", "R13",
    ])
    .expect("widened frame constructs");
    let widened_answer = cmadd_assembled_answer_with_frame_from_repo(
        root,
        &statement,
        &widened_registers,
        &widened_frame,
        &widened_tactic,
        128,
    )
    .expect("the widened frame assembles");
    assert!(widened_answer.contains(
        "let CMADD_REGS = [`RAX`; `RCX`; `RDX`; `RDI`; `RSI`; `R8`; `R9`; `R10`; `R11`; `R13`; `CF`; `ZF`] in"
    ));
    assert!(!widened_answer.contains("@@CMADD_"));
    // The widened answer differs from the original only by the frame/role
    // expansion, not by an unexpanded placeholder or a missing role.
    assert_ne!(widened_answer.as_bytes(), assembled.as_bytes());

    let missing_role_frame =
        CmaddKeptReadFrame::new(&["RAX", "R10", "R11"]).expect("partial frame constructs");
    let err = cmadd_assembled_answer_with_frame_from_repo(
        root,
        &statement,
        &widened_registers,
        &missing_role_frame,
        &widened_tactic,
        128,
    )
    .expect_err("a frame missing the h role must refuse assembly");
    assert!(err.contains("omits"), "unexpected refusal: {err}");
    let unsupported = CmaddRegisterRoles {
        i: "R16".to_string(),
        h: "R11".to_string(),
        r: "RBX".to_string(),
    };
    assert!(unsupported
        .validate()
        .expect_err("R16 is not a supported x86 register")
        .contains("unsupported"));
}

// T11.89.3: an x86 `lea` is a 64-bit modular addition of its address
// expression, not a load.  Every decoded form lowers to a typed `AddressAdd`
// with a versioned destination and versioned base/index reads, and no carry.
#[test]
fn x86_lea_lowers_to_a_typed_address_add_for_every_decoded_form() {
    fn address_add(operands: &[&str]) -> tekmerion::tools::arith_derive::AddressAdd {
        let body = vec![step("lea", operands)];
        let effects = state_effects(Arch::X86, &body).expect("the lea lifts");
        match &effects[0].kind {
            StateEffectKind::AddressAdd(add) => add.clone(),
            other => panic!(
                "lea {} did not lower to an AddressAdd: {other:?}",
                operands[1]
            ),
        }
    }

    // [reg]
    let address = address_add(&["rax", "[rbx]"]);
    assert_eq!(address.base, "rbx@0");
    assert_eq!(address.index, None);
    assert_eq!(address.displacement, 0);
    assert_eq!(
        address.destination, "rax@1",
        "the destination is a normal versioned write"
    );

    // [reg + reg]  (the existing decoder needs a `reg*scale` index, so this is
    // the additive-term fallback)
    let address = address_add(&["rax", "[rbx + rcx]"]);
    assert_eq!(address.base, "rbx@0");
    assert_eq!(address.index, Some(("rcx@0".to_string(), 1)));
    assert_eq!(address.displacement, 0);

    // [reg + reg*scale]
    let address = address_add(&["rax", "[rbx + rcx*8]"]);
    assert_eq!(address.base, "rbx@0");
    assert_eq!(address.index, Some(("rcx@0".to_string(), 8)));
    assert_eq!(address.displacement, 0);

    // [reg + disp]  (signed displacement as the decoder provides it)
    let address = address_add(&["rax", "[rbx - 8]"]);
    assert_eq!(address.base, "rbx@0");
    assert_eq!(address.index, None);
    assert_eq!(address.displacement, -8);

    // [reg + reg*scale + disp]
    let address = address_add(&["rax", "[rbx + rcx*8 - 8]"]);
    assert_eq!(address.base, "rbx@0");
    assert_eq!(address.index, Some(("rcx@0".to_string(), 8)));
    assert_eq!(address.displacement, -8);
}

// T11.89.3 regression control: `lea` writes no flag and reads/writes no memory.
// If the lifter regressed to classifying `lea` as a load (a memory read) or as a
// flag writer, the effect would no longer be an `AddressAdd`, or it would carry
// a flag/memory invalidation.  The carry is live across the `lea` (the following
// `adc` reads it), so the two `adc`s must still compose through the lea.
#[test]
fn x86_lea_is_not_a_flag_write_or_a_memory_access() {
    let body = vec![
        Step::new(1, "adc", vec!["rax".to_string(), "rbx".to_string()]),
        Step::new(
            2,
            "lea",
            vec!["rcx".to_string(), "[rdx + rsi*8 - 8]".to_string()],
        ),
        Step::new(3, "adc", vec!["r8".to_string(), "r9".to_string()]),
    ];
    let effects = state_effects(Arch::X86, &body).expect("the body lifts");
    let lea = &effects[1];
    assert!(
        matches!(lea.kind, StateEffectKind::AddressAdd(_)),
        "lea must be a typed address addition, not a load or flag write: {:?}",
        lea.kind
    );
    assert!(
        lea.invalidation.is_none(),
        "lea must invalidate no register, flag or memory: {:?}",
        lea.invalidation
    );
    let equations = lift_body(Arch::X86, &body).expect("the carry chain survives the lea");
    assert_eq!(
        equations.len(),
        2,
        "only the two adc steps are carry equations; the lea threads the carry through"
    );
}

// T11.89.24: the two-operand pointer the substitution operator emits must yield
// the same product-operand map as the `lea` it replaced.  The emitter's inner
// role assignment (`x86_inner_operand_arrays`) consumes the shared `IndexTracker`
// recogniser, so `mov dst,index; add dst,dst ×3; add dst,base; add dst,disp`
// resolves to the same `(base, index)` pointer as `lea dst,[base+index*8+disp]`.

fn addressed_step(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
    let mut step = Step::new(
        index,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    );
    step.address = address;
    step
}

fn product_roles() -> StateRoleMap {
    StateRoleMap::new("s", "s0")
        .with_array(
            "rcx",
            ArrayRole::limb("rcx", "word x").with_source_value("a"),
        )
        .with_array("r9", ArrayRole::limb("r9", "word y").with_source_value("b"))
}

fn product_plan(outer_head: &str, inner_head: &str, inner_test: &str) -> KernelPlan {
    KernelPlan {
        exec: "BIGNUM_MADD_EXEC".into(),
        state: "s".into(),
        outer_index: "k".into(),
        body_index: "i".into(),
        outer_extent: "p".into(),
        outer_head: outer_head.into(),
        outer_test: "pc + 0x9b".into(),
        inner_head: inner_head.into(),
        inner_test: inner_test.into(),
        result: "z".into(),
        operand_a: "a".into(),
        operand_b: "b".into(),
        operand_c: "c".into(),
        len_m: "m".into(),
        len_n: "n".into(),
        len_p: "p".into(),
    }
}

/// The decoded `bignum_madd` outer preheader and inner body with both `lea`
/// pointers replaced by the substitution operator's `mov`/`add` sequence, at
/// the offsets `objdump -d -M intel --no-show-raw-insn` reports for
/// `bignum_madd_xcii464_instruction_substitution_000.o`: outer head `0x32`,
/// inner head `0x79`, inner test `0x92`.
fn substituted_product_steps() -> Vec<Step> {
    vec![
        addressed_step(0, 0x32, "xor", &["r15", "r15"]),
        addressed_step(1, 0x35, "inc", &["r10"]),
        addressed_step(2, 0x38, "mov", &["rax", "r10"]),
        addressed_step(3, 0x3b, "sub", &["rax", "r8"]),
        addressed_step(4, 0x3e, "cmovb", &["rax", "r15"]),
        addressed_step(5, 0x42, "mov", &["rbx", "rbp"]),
        addressed_step(6, 0x45, "cmp", &["r10", "rbp"]),
        addressed_step(7, 0x48, "cmovb", &["rbx", "r10"]),
        addressed_step(8, 0x4c, "mov", &["rdx", "r10"]),
        addressed_step(9, 0x4f, "sub", &["rdx", "rbx"]),
        addressed_step(10, 0x52, "sub", &["rbx", "rax"]),
        addressed_step(11, 0x55, "jbe", &["0x94"]),
        // `lea r12,[rcx+8*rax]` substituted in place.
        addressed_step(12, 0x57, "mov", &["r12", "rax"]),
        addressed_step(13, 0x5a, "add", &["r12", "r12"]),
        addressed_step(14, 0x5d, "add", &["r12", "r12"]),
        addressed_step(15, 0x60, "add", &["r12", "r12"]),
        addressed_step(16, 0x63, "add", &["r12", "rcx"]),
        // `lea r11,[r9+8*rdx-8]` substituted in place.
        addressed_step(17, 0x66, "mov", &["r11", "rdx"]),
        addressed_step(18, 0x69, "add", &["r11", "r11"]),
        addressed_step(19, 0x6c, "add", &["r11", "r11"]),
        addressed_step(20, 0x6f, "add", &["r11", "r11"]),
        addressed_step(21, 0x72, "add", &["r11", "r9"]),
        addressed_step(22, 0x75, "add", &["r11", "0xfffffffffffffff8"]),
        addressed_step(23, 0x79, "mov", &["rax", "QWORD PTR [r11+rbx*8]"]),
        addressed_step(24, 0x7d, "mul", &["QWORD PTR [r12]"]),
        addressed_step(25, 0x81, "add", &["r12", "0x8"]),
        addressed_step(26, 0x85, "add", &["r13", "rax"]),
        addressed_step(27, 0x88, "adc", &["r14", "rdx"]),
        addressed_step(28, 0x8b, "adc", &["r15", "0x0"]),
        addressed_step(29, 0x8f, "dec", &["rbx"]),
        addressed_step(30, 0x92, "jne", &["0x79"]),
    ]
}

#[test]
fn the_substituted_pointer_maps_the_same_product_operands_as_lea() {
    let roles = product_roles();
    let plan = product_plan("pc + 0x32", "pc + 0x79", "pc + 0x92");
    let operands = x86_inner_operand_arrays(&substituted_product_steps(), &plan, &roles)
        .expect("the substituted pointer resolves to the two array operands");
    assert_eq!(
        operands,
        vec![
            ("rax".to_string(), "r9".to_string()),
            ("qword ptr [r12]".to_string(), "rcx".to_string()),
        ],
        "the substituted `lea` maps `rax` to `b`'s array and `[r12]` to `a`'s"
    );

    // The `lea` form the substitution replaced yields the identical map (the
    // operand tokens keep their decoded spelling, so compare the array halves).
    let lea_steps = vec![
        addressed_step(0, 0x1e, "xor", &["r15", "r15"]),
        addressed_step(1, 0x21, "inc", &["r10"]),
        addressed_step(2, 0x24, "mov", &["rax", "r10"]),
        addressed_step(3, 0x27, "sub", &["rax", "r8"]),
        addressed_step(4, 0x2a, "cmovb", &["rax", "r15"]),
        addressed_step(5, 0x2e, "mov", &["rbx", "rbp"]),
        addressed_step(6, 0x31, "cmp", &["r10", "rbp"]),
        addressed_step(7, 0x34, "cmovb", &["rbx", "r10"]),
        addressed_step(8, 0x38, "mov", &["rdx", "r10"]),
        addressed_step(9, 0x3b, "sub", &["rdx", "rbx"]),
        addressed_step(10, 0x3e, "sub", &["rbx", "rax"]),
        addressed_step(11, 0x41, "jbe", &["0x6b"]),
        addressed_step(12, 0x43, "lea", &["r12", "[rcx+rax*8]"]),
        addressed_step(13, 0x47, "lea", &["r11", "[r9+rdx*8-0x8]"]),
        addressed_step(14, 0x4c, "mov", &["rax", "QWORD PTR [r11+rbx*8]"]),
        addressed_step(15, 0x50, "mul", &["QWORD PTR [r12]"]),
        addressed_step(16, 0x54, "add", &["r12", "0x8"]),
        addressed_step(17, 0x58, "dec", &["rbx"]),
        addressed_step(18, 0x5b, "jne", &["0x4c"]),
    ];
    let lea_plan = product_plan("pc + 0x1e", "pc + 0x4c", "pc + 0x5b");
    let lea_operands = x86_inner_operand_arrays(&lea_steps, &lea_plan, &roles)
        .expect("the lea form maps the same two operands");
    let arrays = |rows: &[(String, String)]| -> Vec<String> {
        rows.iter().map(|(_, array)| array.clone()).collect()
    };
    assert_eq!(
        arrays(&operands),
        arrays(&lea_operands),
        "the substitution preserves the operand->array map"
    );
}

#[test]
fn a_non_affine_address_build_keeps_the_conservative_refusal() {
    // The `r12` build adds a memory operand, which is neither a register nor an
    // immediate: the shared recogniser drops the build rather than guessing, so
    // only one product operand maps and the helper refuses.
    let mut steps = substituted_product_steps();
    steps[16] = addressed_step(16, 0x63, "add", &["r12", "QWORD PTR [r13]"]);
    let plan = product_plan("pc + 0x32", "pc + 0x79", "pc + 0x92");
    assert!(
        x86_inner_operand_arrays(&steps, &plan, &product_roles()).is_none(),
        "an unrecognised address build must not produce a product-operand map"
    );

    // A wrong scale (only two doublings, i.e. `*4`) is likewise not a limb
    // address: the third doubling is replaced by a no-op immediate add.
    let mut scaled = substituted_product_steps();
    scaled[15] = addressed_step(15, 0x60, "add", &["r12", "0x0"]);
    assert!(
        x86_inner_operand_arrays(&scaled, &plan, &product_roles()).is_none(),
        "a non-limb scale must not produce a product-operand map"
    );
}

// T11.91.4: the typed induction-obligation router.  These are the negative
// controls the reviewer asked for: a permuted obligation set still routes to
// `Exit` by identity, and an ambiguous or missing target is refused instead of
// falling back to the next positional `ALL_TAC`.
#[test]
fn the_induction_router_targets_the_exit_by_identity_under_permutation() {
    let canonical = padown_obligations("MIN p n - 1");
    assert_eq!(
        select_obligation(&canonical, &InductionObligation::Exit),
        Ok(4),
        "the decoded PADOWN contract puts the exit last"
    );

    // A deliberately permuted set: the exit is first, the boundary is third.
    let permuted = vec![
        InductionObligation::Exit,
        InductionObligation::BackEdge,
        InductionObligation::BoundaryCase(BoundaryCondition::NonZeroCount {
            count: "MIN p n - 1".to_string(),
        }),
        InductionObligation::Preservation,
        InductionObligation::Initialisation,
    ];
    assert_eq!(
        select_obligation(&permuted, &InductionObligation::Exit),
        Ok(0)
    );
    let (index, branches) =
        route_obligation(&permuted, &InductionObligation::Exit, "EXIT_TAC", "ALL_TAC")
            .expect("the exit occurs exactly once");
    assert_eq!(index, 0);
    assert_eq!(branches[0], "EXIT_TAC");
    assert!(branches[1..].iter().all(|branch| branch == "ALL_TAC"));
}

#[test]
fn the_induction_router_refuses_a_missing_or_ambiguous_obligation() {
    let missing = vec![
        InductionObligation::Initialisation,
        InductionObligation::Preservation,
        InductionObligation::BackEdge,
    ];
    assert_eq!(
        select_obligation(&missing, &InductionObligation::Exit),
        Err(ObligationRouteError::NotFound {
            target: InductionObligation::Exit
        })
    );
    assert!(route_obligation(&missing, &InductionObligation::Exit, "X", "Y").is_err());

    let ambiguous = vec![
        InductionObligation::Exit,
        InductionObligation::Preservation,
        InductionObligation::Exit,
    ];
    assert_eq!(
        select_obligation(&ambiguous, &InductionObligation::Exit),
        Err(ObligationRouteError::Ambiguous {
            target: InductionObligation::Exit,
            occurrences: 2
        })
    );
    assert!(route_obligation(&ambiguous, &InductionObligation::Exit, "X", "Y").is_err());
}

#[test]
fn the_induction_proof_state_identifies_the_exit_by_content() {
    let context = InductionContext {
        entry_pc: 1,
        head_pc: 0x2d,
        test_pc: 0x4e,
        exit_pc: 0x7e,
    };
    let exit = ObligationState {
        pre_pc: 0x4e,
        post_pc: 0x7e,
        final_state: true,
    };
    assert_eq!(
        identify_obligation(&context, &exit),
        Ok(InductionObligation::Exit)
    );
    // A final state that starts at the head is not the exit; the selector must
    // refuse rather than guess.
    let misrouted = ObligationState {
        pre_pc: 0x2d,
        post_pc: 0x7e,
        final_state: true,
    };
    assert!(matches!(
        identify_obligation(&context, &misrouted),
        Err(ObligationRouteError::Unsupported { .. })
    ));
}

#[test]
fn the_relational_ir_is_used_by_weighted_sum_and_montgomery_constructors() {
    let ghost = WeightedSumGhost::for_decoded("j", "K", Quantity::value("d"))
        .expect("a unit-step weighted sum");
    let definition_ir = ghost.definition_ir();
    assert!(matches!(definition_ir, RelationalRelation::WeightedSum(_)));
    assert_eq!(definition_ir.kind(), "weighted-limb-sum");
    assert_eq!(
        ghost.definition(),
        definition_ir
            .to_linear_equation()
            .expect("the weighted limb sum lowers")
    );
    assert_eq!(definition_ir.render(), "Q_j_d = Σ_{j < K} B^j * d");
    let lifted =
        WeightedLimbSum::from_linear_equation(&ghost.definition(), SymbolicWeight::symbolic("j"))
            .expect("the definition lifts back to the IR");
    assert_eq!(RelationalRelation::WeightedSum(lifted), definition_ir);

    let q = |name: &str| Quantity::value(name);
    let pre = InversePrecondition::admit(q("n0"), q("w"));
    let cancellation = EntryCancellation::derive(
        &pre,
        q("z0"),
        q("q"),
        q("u"),
        q("low"),
        q("high"),
        q("t_entry"),
    );
    let product_ir = cancellation.product_split_ir();
    assert!(matches!(
        product_ir,
        RelationalRelation::ProductAccumulator(_)
    ));
    assert_eq!(
        cancellation.product_split,
        product_ir
            .to_linear_equation()
            .expect("the product split lowers")
    );
    let low_ir = cancellation.low_word_ir();
    assert!(matches!(low_ir, RelationalRelation::Carry(_)));
    assert_eq!(
        cancellation.low_word,
        low_ir.to_linear_equation().expect("the low word lowers")
    );
    let composition =
        cancellation.first_limb_composition(q("Z"), q("Y"), q("n"), q("Z_hi"), q("n_hi"));
    let accumulator_ir = composition.accumulator_split_ir();
    assert!(matches!(accumulator_ir, RelationalRelation::Carry(_)));
    assert_eq!(
        composition.accumulator_split,
        accumulator_ir
            .to_linear_equation()
            .expect("the accumulator split lowers")
    );
    let modulus_ir = composition.modulus_split_ir();
    assert!(matches!(modulus_ir, RelationalRelation::Carry(_)));
    assert_eq!(
        composition.modulus_split,
        modulus_ir
            .to_linear_equation()
            .expect("the modulus split lowers")
    );
}

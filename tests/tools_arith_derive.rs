//! Tests for the derived arithmetic invariant (T11.5.2, T11.6.1, T11.6.2).
//!
//! These exercise the typed layer that replaced the fixed `format!` strings in
//! the three arithmetic renderers.  The archived text is kept here, in the
//! test, as the fixture the renderer must reproduce byte for byte.

use tekmerion::tools::arith_derive::{
    compose_body, compose_steps, lift_body, lift_step, sum_over_bound, telescope_iterations,
    widening_products, Arch, Arrays, Atom, Base, BasePoly, BodyComposition, BoundDirection,
    BoundRefusal, CarryTerm, CarryValue, CertificateError, CompositionRefusal, Discharge, ExactInt,
    Expr, InitialCarry, InvariantTerm, LiftRefusal, LinearEquation, LoopBound,
    MultiChannelInvariant, ObligationId, ObligationWitness, ProductChannels, ProductSemantics,
    ProductTerm, ProgramPointId, Quantity, SideCondition, StateVersionId, StepEquation,
    SummationObligation, ValueTerm, ZeroCarryRefusal, ZeroCarryWitness,
};
use tekmerion::tools::derive::{Form, Step};
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::shape::analyze_loop;
use tekmerion::tools::proof_ir::{Bound, CarryEncoding, MemoryRegion, ProofObligation};
use tekmerion::tools::verdict::{adjudicate, ExpectedTheorem};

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

const KERNEL_CONCLUSION: &str = "9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36";
const KERNEL_OBJECT: &str = "69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1";

/// A witness minted from a real `CheckedVerdict` (the kernel-checked path).
fn kernel_witness() -> ZeroCarryWitness {
    let boundary = ProgramPointId::preamble();
    let state = StateVersionId::initial();
    let obligation = ObligationId::preamble_initialization();
    let source = format!(
        "{}/{}@{}",
        obligation.as_str(),
        boundary.as_str(),
        state.as_str()
    );
    let transcript = format!(
        "===VERDICT=== status=checked theorem=PREAMBLE_ZERO_CONFIRMED \
         conclusion_sha256={KERNEL_CONCLUSION} hyp=0 frees=0 axiom_mask=1,2,3 \
         object_sha256={KERNEL_OBJECT}\n"
    );
    let expected =
        ExpectedTheorem::new("PREAMBLE_ZERO_CONFIRMED", KERNEL_CONCLUSION, KERNEL_OBJECT)
            .with_source(&source);
    let verdict = adjudicate(Some(0), true, &transcript, &expected, b"preamble answer")
        .expect("a checked verdict");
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
    assert_eq!(theorem.conclusion_sha256(), KERNEL_CONCLUSION);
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
        .find_map(|(quantity, _)| match quantity {
            Quantity::Product(product) => Some(product),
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
        coefficient.coeffs(),
        [ExactInt::from_i64(-1), ExactInt::from_i64(1)],
        "the shared carry's coefficient is the polynomial B-1"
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
        let expected: Vec<(Quantity, BasePoly)> = expected.terms().to_vec();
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
        term: "x11@0*x12@0".to_string(),
        index: "k".to_string(),
        bound: "N".to_string(),
        outer: None,
    });
    assert_eq!(
        summation.relation.coefficient(&aggregate),
        Some(&BasePoly::constant(-1)),
        "the accumulated contribution is one `PartialSum` atom with the step's sign"
    );
    assert!(
        summation.render_with(Base::Symbol).contains("SUM k < N"),
        "the rendered sum names its decoded bound: {}",
        summation.render_with(Base::Symbol)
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

#[test]
fn a_certificate_with_pending_obligations_is_not_fully_checked() {
    let certificate = summation_certificate();
    assert!(
        !certificate.is_fully_checked(),
        "a certificate with pending bound obligations is not fully checked"
    );
    let outstanding = certificate.check().expect("the algebra still replays");
    assert!(!outstanding.is_fully_checked());
    assert_eq!(
        outstanding.len(),
        2,
        "monotone and bounded are both pending"
    );
}

#[test]
fn a_discharged_bound_condition_clears_the_obligation() {
    let mut certificate = summation_certificate();
    let pending = certificate.pending_obligations();
    assert_eq!(pending.len(), 2, "two bound conditions are pending");

    // Only an explicit witness discharges an obligation.
    certificate.witnesses = pending
        .iter()
        .cloned()
        .map(ObligationWitness::new)
        .collect();
    assert!(
        certificate.pending_obligations().is_empty(),
        "the witnesses clear the pending set"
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

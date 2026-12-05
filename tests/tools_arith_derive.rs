//! Tests for the derived arithmetic invariant (T11.5.2, T11.6.1, T11.6.2).
//!
//! These exercise the typed layer that replaced the fixed `format!` strings in
//! the three arithmetic renderers.  The archived text is kept here, in the
//! test, as the fixture the renderer must reproduce byte for byte.

use tekmerion::tools::arith_derive::{
    lift_step, Arch, Arrays, Atom, CarryValue, Expr, InitialCarry, InvariantTerm, LiftRefusal,
    StepEquation,
};
use tekmerion::tools::derive::{Form, Step};
use tekmerion::tools::proof_ir::CarryEncoding;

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

/// The zero initial carry as the anchors establish it: proved by the preamble
/// initialisation obligation, not requested.
fn proved_zero() -> InitialCarry {
    InitialCarry::ProvedZero {
        obligation: tekmerion::tools::proof_ir::ProofObligation::preamble_initialization_id()
            .to_string(),
    }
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
    assert_eq!(equation.carry_in.register, "CF");
    assert_eq!(
        equation.carry_in.encoding,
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
        arm.carry_in.encoding,
        CarryEncoding::InvertedBooleanFlag,
        "ARM SBCS stores no-borrow, so the mathematical borrow is bitval(~C)"
    );

    let x86 = lift_step(Arch::X86, &[step("sbb", &["rax", "rcx"])]).expect("sbb lifts");
    assert_eq!(x86.form, Form::Sub);
    assert_eq!(
        x86.carry_in.encoding,
        CarryEncoding::BooleanFlag,
        "x86 CF after SBB is the borrow itself"
    );
    assert_ne!(
        arm.carry_in.encoding, x86.carry_in.encoding,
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

// T11.19.5: a *requested* zero is not a *proved* zero.  With no establishing
// obligation (`Unestablished`), the general relation `Z_i + B^i c_i = A_i + D_i
// + c_0` retains the boundary term.
#[test]
fn a_requested_zero_without_an_obligation_retains_the_initial_boundary() {
    let equation = arm_add();
    let carry = CarryValue::from_term(&equation.carry_in);
    let retained = equation.sum_with_initial(
        carry,
        InitialCarry::Unestablished,
        Expr::var("i"),
        &arrays(),
    );
    let rendered = retained.render();
    assert!(
        rendered.contains("c_0"),
        "a zero carry with no obligation must retain the boundary term: {rendered}"
    );
    // Retaining the boundary term must not disturb the left side.
    assert_eq!(
        retained.lhs,
        equation.sum(proved_zero(), Expr::var("i"), &arrays()).lhs,
        "the retained term belongs on the right side"
    );
}

// T11.19.5, anchor-preserving path: the six anchors establish `c_0 = 0` through
// the preamble initialisation obligation, so the term is omitted and the
// rendered invariant is byte-identical.
#[test]
fn a_proved_zero_omits_the_initial_boundary() {
    let equation = arm_add();
    let carry = CarryValue::from_term(&equation.carry_in);
    let proved = equation.sum_with_initial(carry, proved_zero(), Expr::var("i"), &arrays());
    let rendered = proved.render();
    assert!(
        !rendered.contains("c_0"),
        "c_0 = 0 is proved, so it is omitted: {rendered}"
    );
    assert_eq!(
        rendered,
        equation
            .sum(proved_zero(), Expr::var("i"), &arrays())
            .render(),
        "the proved-zero path is the existing anchor rendering"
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

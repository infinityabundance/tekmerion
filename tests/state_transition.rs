//! Tests for the shared certified state-transition calculus (T11.111.5).
//!
//! These exercise the shared decoded operators on the two arithmetic families
//! that use them live: the madd post-store epilogue and the cmadd preamble.
//! Both x86 zeroing idioms (`xor r,r` and `mov r,0`) are covered together with
//! the typed refusal paths.

use tekmerion::tools::arith_derive::{
    compose_transitions, decode_general_register_operand, decode_register_copy_step,
    decode_step_transition, decode_zeroing_step, ScheduleObligationClass, StateAtom, SymbolicTerm,
    TransitionRefusal, TransitionRelation, ZeroingIdiom,
};
use tekmerion::tools::derive::Step;

fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
    Step::new(
        index,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    )
}

fn madd_epilogue() -> Vec<Step> {
    vec![
        step(1, "adc", &["r14", "0x0"]),
        step(2, "adc", &["r15", "0x0"]),
        step(3, "mov", &["r14", "r13"]),
        step(4, "add", &["rsi", "0x8"]),
        step(5, "mov", &["r15", "r14"]),
    ]
}

fn cmadd_preamble_zeroing_xor() -> Vec<Step> {
    vec![
        step(1, "xor", &["r11", "r11"]),
        step(2, "mov", &["r9", "rdx"]),
        step(3, "mov", &["rax", "[r10*8+rsi]"]),
        step(4, "adc", &["r11", "[r10*8+rdi]"]),
        step(5, "sbb", &["rbx", "rbx"]),
        step(6, "mov", &["r10", "[rsi]"]),
    ]
}

fn cmadd_preamble_zeroing_mov() -> Vec<Step> {
    let mut steps = cmadd_preamble_zeroing_xor();
    steps[0] = step(1, "mov", &["r11", "0x0"]);
    steps
}

#[test]
fn the_shared_operators_decode_the_madd_fixture_and_refuse_ambiguity() {
    let steps = madd_epilogue();

    // The shared register-operand decoder used by the live madd copy helper
    // accepts exactly general registers.
    for step in &steps {
        if step.mnemonic == "mov" {
            assert!(step
                .operands
                .iter()
                .all(|operand| decode_general_register_operand(operand).is_some()));
        }
    }
    assert!(decode_general_register_operand("sp").is_none());
    assert!(decode_general_register_operand("rsi").is_some());

    let copy = decode_register_copy_step(&steps[2])
        .expect("madd promotion copy decodes")
        .expect("madd promotion copy is a register copy");
    assert_eq!(copy.dest, "r14");
    assert_eq!(copy.source, "r13");

    // The madd epilogue zero-`adc` shift is a certified carry shift and the
    // pointer advance is a certified immediate pointer step.
    let shift = decode_step_transition("x86", &steps[0]).expect("zero adc decodes");
    assert!(matches!(
        shift.relation,
        TransitionRelation::CarryShift { .. }
    ));
    assert_eq!(shift.role.token(), "limb");
    let advance = decode_step_transition("x86", &steps[3]).expect("pointer add decodes");
    assert!(matches!(
        advance.relation,
        TransitionRelation::PointerAdvance { stride: 8, .. }
    ));

    let certificate = compose_transitions("x86", &steps).expect("madd fixture composes");
    assert_eq!(certificate.transitions.len(), 5);
    assert_eq!(
        certificate.final_state[&StateAtom::register("r14")],
        SymbolicTerm::Initial(StateAtom::register("r13"))
    );
    assert_eq!(
        certificate.final_state[&StateAtom::register("r15")],
        SymbolicTerm::Initial(StateAtom::register("r13"))
    );
    assert_eq!(
        certificate.final_state[&StateAtom::register("rsi")],
        SymbolicTerm::Add(vec![
            SymbolicTerm::Initial(StateAtom::register("rsi")),
            SymbolicTerm::Constant(8),
        ])
    );
    assert!(certificate
        .discharged
        .iter()
        .any(|obligation| { obligation.class == ScheduleObligationClass::FlagOrCarry }));
    assert!(certificate
        .discharged
        .iter()
        .any(|obligation| { obligation.class == ScheduleObligationClass::RegisterReadWrite }));

    // A malformed copy step fails closed through the shared decoder.
    let malformed = step(9, "mov", &["r14"]);
    assert!(matches!(
        decode_register_copy_step(&malformed),
        Err(TransitionRefusal::AmbiguousOperand { .. })
    ));
}

#[test]
fn both_zeroing_idioms_decode_identically_on_the_cmadd_preamble() {
    let xor_steps = cmadd_preamble_zeroing_xor();
    let mov_steps = cmadd_preamble_zeroing_mov();
    assert_eq!(xor_steps[0].mnemonic, "xor");
    assert_eq!(mov_steps[0].mnemonic, "mov");

    let xor_effect = decode_zeroing_step(&xor_steps[0])
        .expect("xor idiom decodes")
        .expect("xor h,h is zeroing");
    let mov_effect = decode_zeroing_step(&mov_steps[0])
        .expect("mov idiom decodes")
        .expect("mov h,0 is zeroing");
    assert_eq!(xor_effect.idiom, ZeroingIdiom::SelfXor);
    assert_eq!(mov_effect.idiom, ZeroingIdiom::MoveZero);
    assert_eq!(xor_effect.target, mov_effect.target);
    assert_eq!(xor_effect.target, "r11");
    assert!(xor_effect.writes_flags);
    assert!(!mov_effect.writes_flags);

    let xor_certificate = compose_transitions("x86", &xor_steps).expect("xor fixture composes");
    let mov_certificate = compose_transitions("x86", &mov_steps).expect("mov fixture composes");
    assert_eq!(
        xor_certificate.transitions.len(),
        mov_certificate.transitions.len()
    );
    // Isolated to the zeroing transition, both idioms establish the same
    // zero accumulator value.  Their flag effects legitimately differ (the
    // self-xor clears carry, the zero-move does not), so the later accumulate
    // reads a literal zero carry for xor and the initial carry for mov.
    let xor_zero = compose_transitions("x86", &xor_steps[..1]).expect("xor zeroing composes");
    let mov_zero = compose_transitions("x86", &mov_steps[..1]).expect("mov zeroing composes");
    assert_eq!(
        xor_zero.final_state[&StateAtom::register("r11")],
        SymbolicTerm::Zero
    );
    assert_eq!(
        mov_zero.final_state[&StateAtom::register("r11")],
        SymbolicTerm::Zero
    );
    assert_eq!(
        xor_certificate.final_state[&StateAtom::register("r11")],
        SymbolicTerm::Add(vec![
            SymbolicTerm::Zero,
            SymbolicTerm::Initial(StateAtom::memory("[r10*8+rdi]")),
            SymbolicTerm::Zero,
        ])
    );
    assert_eq!(
        mov_certificate.final_state[&StateAtom::register("r11")],
        SymbolicTerm::Add(vec![
            SymbolicTerm::Zero,
            SymbolicTerm::Initial(StateAtom::memory("[r10*8+rdi]")),
            SymbolicTerm::Initial(StateAtom::carry()),
        ])
    );
    assert!(matches!(
        xor_certificate.transitions[1].relation,
        TransitionRelation::RegisterCopy { .. }
    ));
    assert!(matches!(
        xor_certificate.transitions[2].relation,
        TransitionRelation::MemoryLoad { .. }
    ));
    assert!(matches!(
        xor_certificate.transitions[3].relation,
        TransitionRelation::Accumulate { .. }
    ));
    assert!(matches!(
        xor_certificate.transitions[4].relation,
        TransitionRelation::BorrowMaterialise { .. }
    ));
    assert!(xor_certificate
        .discharged
        .iter()
        .any(|obligation| { obligation.class == ScheduleObligationClass::FlagOrCarry }));
    assert!(xor_certificate
        .discharged
        .iter()
        .any(|obligation| { obligation.class == ScheduleObligationClass::MemoryAliasing }));
    assert_eq!(
        xor_certificate.fingerprint(),
        compose_transitions("x86", &xor_steps)
            .expect("fixture composes deterministically")
            .fingerprint()
    );

    // An ambiguous zeroing candidate is a typed refusal, not a guess.
    let ambiguous =
        decode_zeroing_step(&step(10, "xor", &["r11"])).expect_err("one-operand xor is ambiguous");
    assert!(matches!(
        ambiguous,
        TransitionRefusal::AmbiguousZeroing { .. }
    ));
    assert_eq!(
        ambiguous.class(),
        ScheduleObligationClass::UnsupportedSemantics
    );
    let unparseable = decode_zeroing_step(&step(11, "mov", &["r11", "@bad"]))
        .expect_err("unparseable move source is ambiguous");
    assert!(matches!(
        unparseable,
        TransitionRefusal::AmbiguousZeroing { .. }
    ));

    // A nonlinear or control-flow step refuses the composition fail closed.
    let nonlinear =
        compose_transitions("x86", &[step(12, "mul", &["r10"])]).expect_err("mul is nonlinear");
    assert!(matches!(nonlinear, TransitionRefusal::NonLinearTerm { .. }));
    let branch = compose_transitions("x86", &[step(13, "jbe", &["0x6b"])])
        .expect_err("branch is control flow");
    assert!(matches!(branch, TransitionRefusal::ControlFlow { .. }));
    assert_eq!(branch.class(), ScheduleObligationClass::ControlFlow);
    let unsupported = compose_transitions("x86", &[step(14, "xchg", &["rax", "rbx"])])
        .expect_err("unmodelled step refuses");
    assert!(matches!(
        unsupported,
        TransitionRefusal::UnsupportedSemantics { .. }
    ));
}

//! Tests for the shared certified state-transition calculus (T11.111.5).
//!
//! These exercise the shared decoded operators on the two arithmetic families
//! that use them live: the madd post-store epilogue and the cmadd preamble.
//! Both x86 zeroing idioms (`xor r,r` and `mov r,0`) are covered together with
//! the typed refusal paths.

use tekmerion::tools::arith_derive::{
    compose_transitions, decode_general_register_operand, decode_register_copy_step,
    decode_step_transition, decode_zeroing_step, x86_flag_model, DoubleShiftDirection, FlagEffect,
    FlagId, ScheduleObligationClass, StateAtom, SymbolicTerm, TransitionRefusal,
    TransitionRelation, ZeroingIdiom,
};
use tekmerion::tools::derive::{instruction_effects, Step};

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

#[test]
fn sbb_r_r_then_not_r_composes_as_the_complement_mask() {
    let steps = vec![step(1, "sbb", &["rbx", "rbx"]), step(2, "not", &["rbx"])];
    let certificate = compose_transitions("x86", &steps).expect("the complement mask composes");
    assert_eq!(certificate.transitions.len(), 2);
    assert!(matches!(
        certificate.transitions[0].relation,
        TransitionRelation::BorrowMaterialise { .. }
    ));
    assert!(matches!(
        certificate.transitions[1].relation,
        TransitionRelation::ComplementMask { .. }
    ));
    assert_eq!(certificate.transitions[1].role.token(), "borrow");
    assert!(matches!(
        certificate.final_state[&StateAtom::register("rbx")],
        SymbolicTerm::MaskComplement(_)
    ));
    assert!(matches!(
        certificate.final_state[&StateAtom::carry()],
        SymbolicTerm::CarryOut { ref kind, .. } if kind == "borrow"
    ));
    assert!(certificate
        .discharged
        .iter()
        .any(|obligation| obligation.class == ScheduleObligationClass::RegisterReadWrite));
    assert!(certificate
        .discharged
        .iter()
        .any(|obligation| obligation.class == ScheduleObligationClass::FlagOrCarry));

    // A later instruction that clobbers the carry makes the sbb carry dead,
    // so the same pair still composes before that instruction.
    let clobber = vec![
        step(1, "sbb", &["rbx", "rbx"]),
        step(2, "not", &["rbx"]),
        step(3, "xor", &["r10", "r10"]),
    ];
    assert!(compose_transitions("x86", &clobber).is_ok());

    // The width-suffixed spelling is the same complement mask.
    let suffixed = vec![step(1, "sbbq", &["rbx", "rbx"]), step(2, "notq", &["rbx"])];
    assert!(compose_transitions("x86", &suffixed).is_ok());
}

#[test]
fn complement_mask_refuses_unknown_values_and_live_carry_ambiguity() {
    // `not` alone is the complement of an unknown value: refused both in a
    // composition and through the single-step decoder.
    let unknown = compose_transitions("x86", &[step(1, "not", &["rbx"])])
        .expect_err("not of an unknown value is refused");
    assert!(matches!(
        unknown,
        TransitionRefusal::UnsupportedSemantics { .. }
    ));
    assert!(matches!(
        decode_step_transition("x86", &step(1, "not", &["rbx"])),
        Err(TransitionRefusal::UnsupportedSemantics { .. })
    ));

    // A different preceding instruction or a different register is not the
    // materialised mask.
    for body in [
        vec![step(1, "xor", &["rbx", "rbx"]), step(2, "not", &["rbx"])],
        vec![step(1, "sbb", &["rbx", "rbx"]), step(2, "not", &["rcx"])],
        vec![
            step(1, "sbb", &["rbx", "rbx"]),
            step(2, "mov", &["rax", "rbx"]),
            step(3, "not", &["rbx"]),
        ],
    ] {
        let refusal = compose_transitions("x86", &body)
            .expect_err("not not directly after the matching sbb r,r is refused");
        assert!(matches!(
            refusal,
            TransitionRefusal::UnsupportedSemantics { .. }
        ));
    }

    // A later carry reader keeps the sbb carry live, so the complement-mask
    // encoding is ambiguous and refused rather than guessed.
    let live = vec![
        step(1, "sbb", &["rbx", "rbx"]),
        step(2, "not", &["rbx"]),
        step(3, "adc", &["rdx", "rax"]),
    ];
    let refusal =
        compose_transitions("x86", &live).expect_err("a live carry after the pair is refused");
    match refusal {
        TransitionRefusal::UnsupportedSemantics { detail, .. } => {
            assert!(detail.contains("live"), "{detail}");
        }
        other => panic!("expected UnsupportedSemantics, got {other:?}"),
    }

    // Malformed operands are typed refusals.
    let two = compose_transitions(
        "x86",
        &[
            step(1, "sbb", &["rbx", "rbx"]),
            step(2, "not", &["rbx", "rcx"]),
        ],
    )
    .expect_err("two-operand not is ambiguous");
    assert!(matches!(two, TransitionRefusal::AmbiguousOperand { .. }));
    let memory = compose_transitions(
        "x86",
        &[step(1, "sbb", &["rbx", "rbx"]), step(2, "not", &["[rsi]"])],
    )
    .expect_err("memory not is unsupported");
    assert!(matches!(
        memory,
        TransitionRefusal::UnsupportedSemantics { .. }
    ));
}

#[test]
fn shld_shrd_immediate_double_shifts_compose_with_exact_width_and_flags() {
    let steps = vec![
        step(1, "mov", &["r9", "[rsi]"]),
        step(2, "shld", &["r10", "r9", "0x9"]),
        step(3, "shrd", &["r8", "r10", "0x37"]),
    ];
    let certificate = compose_transitions("x86", &steps).expect("double shifts compose");
    assert_eq!(certificate.transitions.len(), 3);
    match &certificate.transitions[1].relation {
        TransitionRelation::DoubleShift {
            target,
            source,
            direction,
            width,
            count,
        } => {
            assert_eq!(target, &StateAtom::register("r10"));
            assert_eq!(source, &StateAtom::register("r9"));
            assert_eq!(*direction, DoubleShiftDirection::Left);
            assert_eq!(*width, 64);
            assert_eq!(*count, 9);
        }
        other => panic!("expected a double-shift relation, got {other:?}"),
    }
    match &certificate.transitions[2].relation {
        TransitionRelation::DoubleShift {
            target,
            source,
            direction,
            width,
            count,
        } => {
            assert_eq!(target, &StateAtom::register("r8"));
            assert_eq!(source, &StateAtom::register("r10"));
            assert_eq!(*direction, DoubleShiftDirection::Right);
            assert_eq!(*width, 64);
            assert_eq!(*count, 55);
        }
        other => panic!("expected a double-shift relation, got {other:?}"),
    }
    match &certificate.final_state[&StateAtom::register("r10")] {
        SymbolicTerm::DoubleShift {
            direction,
            width,
            count,
            target,
            source,
        } => {
            assert_eq!(*direction, DoubleShiftDirection::Left);
            assert_eq!(*width, 64);
            assert_eq!(*count, 9);
            assert!(matches!(**target, SymbolicTerm::Initial(_)));
            assert!(matches!(**source, SymbolicTerm::Initial(_)));
        }
        other => panic!("expected a symbolic double shift, got {other:?}"),
    }
    assert!(matches!(
        certificate.final_state[&StateAtom::carry()],
        SymbolicTerm::CarryOut { ref kind, .. } if kind == "shrd"
    ));
    assert!(certificate
        .discharged
        .iter()
        .any(|obligation| obligation.class == ScheduleObligationClass::RegisterReadWrite));
    assert!(certificate
        .discharged
        .iter()
        .any(|obligation| obligation.class == ScheduleObligationClass::FlagOrCarry));

    // The 16/32-bit forms carry their own exact width and count range.
    let w16 = compose_transitions("x86", &[step(1, "shld", &["ax", "bx", "0xf"])])
        .expect("16-bit shld composes");
    assert!(matches!(
        w16.transitions[0].relation,
        TransitionRelation::DoubleShift {
            width: 16,
            count: 15,
            direction: DoubleShiftDirection::Left,
            ..
        }
    ));
    let w32 = compose_transitions("x86", &[step(1, "shrd", &["eax", "ebx", "0x1f"])])
        .expect("32-bit shrd composes");
    assert!(matches!(
        w32.transitions[0].relation,
        TransitionRelation::DoubleShift {
            width: 32,
            count: 31,
            direction: DoubleShiftDirection::Right,
            ..
        }
    ));

    let effects = instruction_effects(&step(1, "shld", &["r10", "r9", "0x9"]), "x86")
        .expect("shld is modelled");
    assert_eq!(effects.registers, vec!["r10".to_string()]);
    assert!(effects.writes_flags);
    assert!(!effects.writes_memory);
    assert!(!effects.control_flow);
    let model = x86_flag_model("shld", &[]).expect("shld flag model");
    assert_eq!(model.carry_in(), None);
    assert_eq!(model.effect(FlagId::Cf), FlagEffect::Written);
    assert_eq!(model.effect(FlagId::Of), FlagEffect::Undefined);
    let model_s = x86_flag_model("shrdq", &[]).expect("suffixed shrd flag model");
    assert_eq!(model_s.effect(FlagId::Zf), FlagEffect::Written);
}

#[test]
fn double_shift_refuses_bad_forms_and_sbb_mask_stays_fail_closed() {
    let bad_forms = vec![
        step(1, "shld", &["r10", "r9", "0"]),
        step(1, "shld", &["r10", "r9", "64"]),
        step(1, "shld", &["r10", "r9", "0x40"]),
        step(1, "shld", &["rax", "eax", "1"]),
        step(1, "shld", &["al", "bl", "1"]),
        step(1, "shld", &["r10", "r9", "cl"]),
        step(1, "shld", &["r10", "r9"]),
        step(1, "shld", &["r10", "r9", "1", "2"]),
        step(1, "shld", &["[rax]", "r9", "1"]),
        step(1, "shld", &["r10", "[rsi]", "1"]),
        step(1, "shld", &["r10", "0x1", "1"]),
        step(1, "shld", &["r10", "@bad", "1"]),
        step(1, "shrd", &["r10", "r9", "0"]),
        step(1, "shrd", &["r10", "r9", "cl"]),
        step(1, "shrd", &["r10", "r9", "64"]),
    ];
    for bad in bad_forms {
        let refusal = compose_transitions("x86", &[bad.clone()])
            .expect_err("malformed double shift is refused");
        assert!(matches!(
            refusal,
            TransitionRefusal::UnsupportedSemantics { .. }
                | TransitionRefusal::AmbiguousOperand { .. }
        ));
    }
    match decode_step_transition("x86", &step(1, "shld", &["r10", "r9", "cl"])) {
        Err(TransitionRefusal::UnsupportedSemantics { detail, .. }) => {
            assert!(detail.contains("register"), "{detail}");
        }
        other => panic!("expected a register-count refusal, got {other:?}"),
    }
    let unknown = compose_transitions("x86", &[step(1, "shld", &["r10", "@src", "1"])])
        .expect_err("an unknown source operand is ambiguous");
    assert!(matches!(
        unknown,
        TransitionRefusal::AmbiguousOperand { .. }
    ));
    assert!(compose_transitions("x86", &[step(1, "shld", &["r10", "r9", "63"])]).is_ok());
    assert!(compose_transitions("x86", &[step(1, "shld", &["eax", "ebx", "31"])]).is_ok());

    // The T11.139.39 `sbb r,r; not r` mask relationship stays fail-closed.
    let live = vec![
        step(1, "sbb", &["rbx", "rbx"]),
        step(2, "not", &["rbx"]),
        step(3, "adc", &["rdx", "rax"]),
    ];
    match compose_transitions("x86", &live).expect_err("live carry is refused") {
        TransitionRefusal::UnsupportedSemantics { detail, .. } => {
            assert!(detail.contains("live"), "{detail}");
        }
        other => panic!("expected a live-carry refusal, got {other:?}"),
    }
    assert!(matches!(
        decode_step_transition("x86", &step(1, "not", &["rbx"])),
        Err(TransitionRefusal::UnsupportedSemantics { .. })
    ));
    assert!(matches!(
        decode_step_transition("x86", &step(1, "sbb", &["rbx", "rcx"])),
        Err(TransitionRefusal::UnsupportedSemantics { .. })
    ));
}

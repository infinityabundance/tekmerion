//! T11.139.20 — private x86 decode fixtures for immediate `shld`/`shrd`
//! double shifts and the `sbb r,r; not r` borrow mask.
//!
//! The fixtures live under `research/dev-corpus/private-x86-t11_139_shld/` and
//! are synthetic development routines (no benchmark, reserve or protected
//! target).  These tests exercise the certified double-shift transition, its
//! exact width/count, the decoded flag effects, its composition with the
//! T11.139.39 mask calculus, and the incorrect-control register-count refusal.

use tekmerion::tools::arith_derive::{
    compose_transitions, decode_step_transition, state_effects, Arch, DoubleShiftDirection,
    LiftRefusal, StateAtom, StateEffectKind, SymbolicTerm, TransitionRefusal, TransitionRelation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::{parse_disassembly, trim_x86_prefix};

const SHLD_SBB_DIS: &str =
    include_str!("../research/dev-corpus/private-x86-t11_139_shld/shld_sbb_mask.dis");
const SHLD_REG_DIS: &str =
    include_str!("../research/dev-corpus/private-x86-t11_139_shld/shld_reg_count.dis");

fn trimmed(text: &str, name: &str) -> Vec<Step> {
    trim_x86_prefix(parse_disassembly(text), name).expect("trimmed x86 fixture")
}

fn prefix_without_ret(steps: &[Step]) -> Vec<Step> {
    steps
        .iter()
        .take_while(|step| step.mnemonic != "ret")
        .cloned()
        .collect()
}

#[test]
fn private_shld_sbb_fixture_composes_the_shifts_and_the_mask() {
    let steps = trimmed(SHLD_SBB_DIS, "shld_sbb_mask");
    let shifts: Vec<&Step> = steps.iter().filter(|s| s.mnemonic == "shld").collect();
    assert_eq!(shifts.len(), 2, "fixture carries two shld shifts");
    assert_eq!(shifts[0].operands, vec!["r10", "r9", "0x9"]);
    assert_eq!(shifts[1].operands, vec!["r9", "r8", "0x1"]);
    assert_eq!(
        steps
            .iter()
            .filter(|s| s.mnemonic == "sbb" && s.operands == ["rcx", "rcx"])
            .count(),
        1
    );
    assert_eq!(
        steps
            .iter()
            .filter(|s| s.mnemonic == "not" && s.operands == ["rcx"])
            .count(),
        1
    );

    let prefix = prefix_without_ret(&steps);
    let certificate =
        compose_transitions("x86", &prefix).expect("the shld / sbb mask fixture composes");
    assert_eq!(certificate.transitions.len(), prefix.len());
    match &certificate.transitions[0].relation {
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
        other => panic!("expected the first shld transition, got {other:?}"),
    }
    match &certificate.transitions[1].relation {
        TransitionRelation::DoubleShift {
            target,
            source,
            direction,
            width,
            count,
        } => {
            assert_eq!(target, &StateAtom::register("r9"));
            assert_eq!(source, &StateAtom::register("r8"));
            assert_eq!(*direction, DoubleShiftDirection::Left);
            assert_eq!(*width, 64);
            assert_eq!(*count, 1);
        }
        other => panic!("expected the second shld transition, got {other:?}"),
    }
    assert!(certificate.transitions.iter().any(|transition| matches!(
        transition.relation,
        TransitionRelation::BorrowMaterialise { .. }
    )));
    assert!(certificate.transitions.iter().any(|transition| matches!(
        transition.relation,
        TransitionRelation::ComplementMask { .. }
    )));
    assert!(matches!(
        certificate.final_state[&StateAtom::register("rcx")],
        SymbolicTerm::MaskComplement(_)
    ));
    assert!(matches!(
        certificate.final_state[&StateAtom::register("r10")],
        SymbolicTerm::DoubleShift { count: 9, .. }
    ));

    // The complete lifted effect stream records the exact width/count and
    // flag effects for both shifts.
    let effects = state_effects(Arch::X86, &prefix).expect("the fixture's effects lift");
    assert_eq!(effects.len(), prefix.len());
    match &effects[0].kind {
        StateEffectKind::DoubleShift {
            direction,
            width,
            count,
            destination,
            ..
        } => {
            assert_eq!(*direction, DoubleShiftDirection::Left);
            assert_eq!(*width, 64);
            assert_eq!(*count, 9);
            assert_eq!(destination, "r10@1");
        }
        other => panic!("expected a DoubleShift effect, got {other:?}"),
    }
    assert!(matches!(
        effects[1].kind,
        StateEffectKind::DoubleShift { count: 1, .. }
    ));
}

#[test]
fn private_shld_register_count_incorrect_control_is_refused() {
    let steps = trimmed(SHLD_REG_DIS, "shld_reg_count");
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].mnemonic, "shld");
    assert_eq!(steps[0].operands, vec!["r10", "r9", "cl"]);

    let refusal = compose_transitions("x86", &steps[..1])
        .expect_err("a register shift count is refused by the transition calculus");
    match refusal {
        TransitionRefusal::UnsupportedSemantics { detail, .. } => {
            assert!(detail.contains("register"), "{detail}");
        }
        other => panic!("expected an UnsupportedSemantics refusal, got {other:?}"),
    }
    assert!(matches!(
        decode_step_transition("x86", &steps[0]),
        Err(TransitionRefusal::UnsupportedSemantics { .. })
    ));
    assert!(matches!(
        state_effects(Arch::X86, &steps[..1]),
        Err(LiftRefusal::UnsupportedShape)
    ));

    // Wrong width/count and unknown-source controls are refused before the
    // kernel; a zero or out-of-width count is never guessed.
    for bad in [
        Step::new(1, "shld", vec!["r10".into(), "r9".into(), "0".into()]),
        Step::new(1, "shld", vec!["r10".into(), "r9".into(), "64".into()]),
        Step::new(1, "shld", vec!["rax".into(), "eax".into(), "1".into()]),
        Step::new(1, "shld", vec!["r10".into(), "[rsi]".into(), "1".into()]),
        Step::new(1, "shld", vec!["r10".into(), "@bad".into(), "1".into()]),
    ] {
        assert!(compose_transitions("x86", &[bad.clone()]).is_err());
    }
}

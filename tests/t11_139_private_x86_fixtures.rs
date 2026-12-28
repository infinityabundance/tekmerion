//! T11.139.39 — private x86 decode fixture for the `sbb r,r; not r`
//! complement-mask order.
//!
//! The fixture lives under `research/dev-corpus/private-x86-t11_139/` and is a
//! synthetic development routine (no benchmark, reserve or protected target).
//! These tests exercise the decoded order and the incorrect-control refusals
//! for the complement-mask compositional lifting.

use tekmerion::tools::arith_derive::{
    compose_transitions, decode_step_transition, StateAtom, SymbolicTerm, TransitionRefusal,
    TransitionRelation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::{parse_disassembly, trim_x86_prefix};

const SBB_NOT_DIS: &str =
    include_str!("../research/dev-corpus/private-x86-t11_139/sbb_not_mask.dis");

fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
    Step::new(
        index,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    )
}

fn trimmed(text: &str, name: &str) -> Vec<Step> {
    trim_x86_prefix(parse_disassembly(text), name).expect("trimmed x86 fixture")
}

#[test]
fn private_sbb_not_fixture_decodes_the_order_and_composes_the_complement_mask() {
    let steps = trimmed(SBB_NOT_DIS, "sbb_not_mask");
    let sbb = steps
        .iter()
        .position(|s| s.mnemonic == "sbb" && s.operands == ["rcx", "rcx"])
        .expect("fixture carries `sbb rcx,rcx`");
    let not = steps
        .iter()
        .position(|s| s.mnemonic == "not" && s.operands == ["rcx"])
        .expect("fixture carries `not rcx`");
    assert_eq!(not, sbb + 1, "`not rcx` immediately follows the sbb mask");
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

    // Compose the prefix through the flag-clobbering zeroing (the trailing
    // `ret` is control flow and belongs to a different obligation class).
    let prefix: Vec<Step> = steps
        .iter()
        .take_while(|s| s.mnemonic != "ret")
        .cloned()
        .collect();
    let certificate = compose_transitions("x86", &prefix)
        .expect("the sbb r,r; not r order composes as the complement mask");
    assert!(certificate.transitions.iter().any(|transition| {
        matches!(
            transition.relation,
            TransitionRelation::ComplementMask { .. }
        )
    }));
    assert!(matches!(
        certificate.final_state[&StateAtom::register("rcx")],
        SymbolicTerm::MaskComplement(_)
    ));
}

#[test]
fn private_sbb_not_incorrect_controls_are_refused() {
    // The single-step decoder never treats `not r` as a known complement.
    assert!(matches!(
        decode_step_transition("x86", &step(1, "not", &["rcx"])),
        Err(TransitionRefusal::UnsupportedSemantics { .. })
    ));
    // `not` before the sbb, after a non-materialising instruction, of another
    // register, or with a live carry reader afterwards is refused.
    let bad_sequences = vec![
        vec![step(1, "not", &["rcx"]), step(2, "sbb", &["rcx", "rcx"])],
        vec![step(1, "xor", &["rcx", "rcx"]), step(2, "not", &["rcx"])],
        vec![step(1, "sbb", &["rcx", "rcx"]), step(2, "not", &["rdx"])],
        vec![
            step(1, "sbb", &["rcx", "rcx"]),
            step(2, "not", &["rcx"]),
            step(3, "adc", &["rax", "rbx"]),
        ],
    ];
    for body in bad_sequences {
        let refusal = compose_transitions("x86", &body).expect_err("incorrect control is refused");
        assert!(matches!(
            refusal,
            TransitionRefusal::UnsupportedSemantics { .. }
        ));
    }
    let malformed = compose_transitions(
        "x86",
        &[
            step(1, "sbb", &["rcx", "rcx"]),
            step(2, "not", &["rcx", "rdx"]),
        ],
    )
    .expect_err("two-operand not is ambiguous");
    assert!(matches!(
        malformed,
        TransitionRefusal::AmbiguousOperand { .. }
    ));
}

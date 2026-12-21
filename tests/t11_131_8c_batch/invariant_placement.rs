//! Ported `dev/invariant_placement/test_placement.py` (T11.131.8c).
//!
//! Exercises the native `dev_invariant_placement_placement` and
//! `dev_invariant_placement_demo` library modules. No Python runtime.

use std::collections::BTreeMap;

use tekmerion::tools::dev_invariant_placement_demo as demo;
use tekmerion::tools::dev_invariant_placement_placement as placement;
use tekmerion::tools::dev_invariant_placement_placement::{
    i_instr, Affine, Invariant, Operand, PlacementError, Program,
};

fn reg(name: &str) -> Operand {
    Operand::reg(name)
}

fn i(op: &str, args: &[Operand]) -> placement::Instr {
    i_instr(op, args, None, None)
}

fn prog_for_negative() -> (Program, Invariant, Vec<usize>) {
    demo::negative_control().expect("negative control")
}

#[test]
fn test_old_cut_contributions_equal() {
    let model = demo::class_a_program().unwrap();
    let res = placement::residual(&model.program, model.old_cut, &model.invariant).unwrap();
    assert!(res.contributions_equal);
    assert_eq!(res.difference, res.high.sub(&res.expected));
    assert_eq!(res.monomials, 5);
}

#[test]
fn test_old_cut_residual_nonzero() {
    let model = demo::class_a_program().unwrap();
    let res = placement::residual(&model.program, model.old_cut, &model.invariant).unwrap();
    assert!(!res.difference.is_zero());
    assert!(res.monomials > 0);
}

#[test]
fn test_later_cut_contributions_distinct() {
    let model = demo::class_a_program().unwrap();
    let res = placement::residual(&model.program, model.later_cut, &model.invariant).unwrap();
    assert!(!res.contributions_equal);
    assert_ne!(res.low, res.high);
}

#[test]
fn test_later_cut_residual_zero() {
    let model = demo::class_a_program().unwrap();
    let res = placement::residual(&model.program, model.later_cut, &model.invariant).unwrap();
    assert!(res.difference.is_zero());
    assert_eq!(res.monomials, 0);
}

#[test]
fn test_selection_selects_later_cut() {
    let model = demo::class_a_program().unwrap();
    let result =
        placement::select_cut(&model.program, &model.invariant, None, None, None, true).unwrap();
    assert_eq!(result.selected.cut, model.later_cut);
    assert_eq!(result.selected.monomials, 0);
    assert!(!result.selected.contributions_equal);
}

#[test]
fn test_old_cut_refused_as_equal() {
    let model = demo::class_a_program().unwrap();
    let result =
        placement::select_cut(&model.program, &model.invariant, None, None, None, true).unwrap();
    let status = result
        .evaluated
        .iter()
        .find(|(uid, _, _)| *uid == model.old_cut)
        .map(|(_, _, status)| status.clone())
        .expect("old cut evaluated");
    assert!(status.contains("a13b == a14b"), "{status}");
}

#[test]
fn test_epilogue_cuts_intercept_all_paths() {
    let model = demo::class_a_program().unwrap();
    for cut in [model.old_cut, model.later_cut] {
        assert!(model
            .program
            .intercepts_all(cut, model.program.entry_uid, model.program.exit_uid));
    }
}

#[test]
fn test_cut_before_loop_refused() {
    let model = demo::class_a_program().unwrap();
    let before_loop = model.program.find("mov", &[reg("R13"), reg("X0")]).unwrap();
    assert!(!model.program.intercepts_all(
        before_loop,
        model.program.entry_uid,
        model.program.exit_uid
    ));
    let error = placement::select_cut(
        &model.program,
        &model.invariant,
        Some(&[before_loop]),
        None,
        None,
        true,
    )
    .expect_err("cut before loop must be refused");
    assert!(matches!(error, PlacementError::SelectionRefused(_)));
}

#[test]
fn test_cut_after_exit_refused() {
    let model = demo::class_a_program().unwrap();
    let error = placement::select_cut(
        &model.program,
        &model.invariant,
        Some(&[model.program.end_uid]),
        None,
        None,
        true,
    )
    .expect_err("cut after exit must be refused");
    assert!(matches!(error, PlacementError::SelectionRefused(_)));
}

#[test]
fn test_negative_control_refused() {
    let (program, invariant, candidates) = prog_for_negative();
    for cut in &candidates {
        assert!(!program.intercepts_all(*cut, program.entry_uid, program.exit_uid));
    }
    let error = placement::select_cut(&program, &invariant, Some(&candidates), None, None, true)
        .expect_err("negative control must be refused");
    assert!(matches!(error, PlacementError::SelectionRefused(_)));
}

#[test]
fn test_deterministic_tie_break() {
    let model = demo::class_a_program().unwrap();
    let first =
        placement::select_cut(&model.program, &model.invariant, None, None, None, true).unwrap();
    let second =
        placement::select_cut(&model.program, &model.invariant, None, None, None, true).unwrap();
    assert_eq!(first.selected.cut, second.selected.cut);
    let mut zero_cuts = Vec::new();
    for cut in model.program.points() {
        if !model
            .program
            .intercepts_all(cut, model.program.entry_uid, model.program.exit_uid)
        {
            continue;
        }
        let res = placement::residual(&model.program, cut, &model.invariant).unwrap();
        if res.monomials == 0 && !res.contributions_equal {
            zero_cuts.push(cut);
        }
    }
    assert!(zero_cuts.len() > 1, "tie-break needs a real tie");
    let min_cut = *zero_cuts.iter().min().unwrap();
    assert_eq!(first.selected.cut, min_cut);
}

fn unknown_program() -> Program {
    let mut seeds = BTreeMap::new();
    seeds.insert("R13".to_string(), "L13".to_string());
    seeds.insert("R14".to_string(), "L14".to_string());
    seeds.insert("R15".to_string(), "L15".to_string());
    Program::new(
        vec![(
            "e".to_string(),
            vec![
                i("mov", &[reg("R13"), reg("L13")]),
                i("frobnicate", &[reg("R13")]),
                i("halt", &[]),
            ],
        )],
        "e",
        seeds,
        "cf_in",
    )
    .unwrap()
}

#[test]
fn test_unknown_instruction_refused() {
    let program = unknown_program();
    let after_unknown = program.find("halt", &[]).unwrap();
    let invariant = Invariant::new("x", "R13", "R14", "R15");
    let error = placement::residual(&program, after_unknown, &invariant)
        .expect_err("unknown instruction must be refused");
    assert!(matches!(error, PlacementError::UnknownInstruction(_)));
}

#[test]
fn test_unknown_instruction_refused_by_selector() {
    let program = unknown_program();
    let after_unknown = program.find("halt", &[]).unwrap();
    let invariant = Invariant::new("x", "R13", "R14", "R15");
    let error = placement::select_cut(
        &program,
        &invariant,
        Some(&[after_unknown]),
        None,
        None,
        true,
    )
    .expect_err("unknown instruction must be refused");
    assert!(matches!(error, PlacementError::UnknownInstruction(_)));
}

#[test]
fn test_affine_algebra() {
    let a = Affine::symbol("a", 1);
    let b = Affine::symbol("b", 1);
    assert_eq!(a.add(&b).sub(&b), a);
    assert!(a.sub(&a).is_zero());
    assert_eq!(a.add(&a).terms, vec![("a".to_string(), 2)]);
    assert_eq!(Affine::symbol("a", 0), Affine::constant(0));
    assert_eq!(a.scale(3).terms, vec![("a".to_string(), 3)]);
    assert_eq!(a.add(&Affine::constant(2)).num_monomials(), 2);
}

#[test]
fn test_mov_add_adc_sub_sbb_mul() {
    let mut seeds = BTreeMap::new();
    for name in ["A", "B", "C", "D", "E"] {
        seeds.insert(name.to_string(), name.to_string());
    }
    let program = Program::new(
        vec![(
            "e".to_string(),
            vec![
                i("mov", &[reg("R1"), reg("A")]),
                i("add", &[reg("R1"), reg("B")]),
                i("adc", &[reg("R2"), reg("C")]),
                i("sub", &[reg("R3"), reg("D")]),
                i("sbb", &[reg("R4"), reg("E")]),
                i("mul", &[reg("R5"), reg("R6"), reg("X"), reg("Y")]),
                i("halt", &[]),
            ],
        )],
        "e",
        seeds,
        "cf_in",
    )
    .unwrap();
    let cut = program.find("halt", &[]).unwrap();
    let (regs, _carry) = placement::symbolic_state(&program, cut, None).unwrap();
    assert_eq!(
        regs["R1"],
        Affine::symbol("A", 1).add(&Affine::symbol("B", 1))
    );
    assert_eq!(
        regs["R2"],
        Affine::symbol("C", 1).add(&Affine::symbol("cf_1", 1))
    );
    assert_eq!(regs["R3"], Affine::symbol("D", -1));
    assert_eq!(
        regs["R4"],
        Affine::symbol("E", -1).sub(&Affine::symbol("cf_3", 1))
    );
    assert_eq!(regs["R5"], Affine::symbol("mulLo_5", 1));
    assert_eq!(regs["R6"], Affine::symbol("mulHi_5", 1));
}

#[test]
fn test_four_obligations() {
    let model = demo::class_a_program().unwrap();
    let result =
        placement::select_cut(&model.program, &model.invariant, None, None, None, true).unwrap();
    let obligations =
        placement::check_obligations(&model.program, &model.invariant, result.selected.cut)
            .unwrap();
    let names: Vec<&str> = obligations.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["initialisation", "preservation", "exit", "termination"]
    );
    let by_name = |name: &str| {
        obligations
            .iter()
            .find(|o| o.name == name)
            .unwrap_or_else(|| panic!("missing obligation {name}"))
    };
    assert_eq!(by_name("initialisation").status, "holds");
    assert_eq!(by_name("preservation").status, "holds");
    assert_eq!(by_name("exit").status, "holds");
    assert_eq!(by_name("termination").status, "structural");
}

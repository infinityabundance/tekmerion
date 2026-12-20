//! Native Rust port of `dev/invariant_placement/demo.py` (T11.131.7e).

use std::collections::BTreeMap;

use crate::tools::dev_invariant_placement_placement as placement;
use placement::{i_instr, Invariant, Operand, PlacementError, Program};

pub struct Model {
    pub program: Program,
    pub invariant: Invariant,
    pub old_cut: usize,
    pub later_cut: usize,
}

fn op_reg(name: &str) -> Operand {
    Operand::reg(name)
}

pub fn class_a_program() -> Result<Model, PlacementError> {
    let blocks = vec![
        (
            "start".to_string(),
            vec![
                i_instr("mov", &[op_reg("R13"), op_reg("X0")], None, None),
                i_instr("mov", &[op_reg("R14"), op_reg("X1")], None, None),
                i_instr("mov", &[op_reg("R15"), op_reg("X2")], None, None),
                i_instr("jmp", &[], Some("outer_head"), Some("jmp outer_head")),
            ],
        ),
        (
            "outer_head".to_string(),
            vec![
                i_instr(
                    "mul",
                    &[op_reg("R12"), op_reg("R11"), op_reg("R8"), op_reg("R9")],
                    None,
                    None,
                ),
                i_instr("add", &[op_reg("R13"), op_reg("R12")], None, None),
                i_instr("adc", &[op_reg("R14"), op_reg("R11")], None, None),
                i_instr("adc", &[op_reg("R15"), Operand::imm(0)], None, None),
                i_instr("mov", &[op_reg("R13"), op_reg("R14")], None, None),
                i_instr("add", &[op_reg("rsi"), Operand::imm(8)], None, None),
                i_instr("cmp", &[op_reg("r10"), op_reg("rdi")], None, None),
                i_instr("mov", &[op_reg("R14"), op_reg("R15")], None, None),
                i_instr("jb", &[], Some("outer_head"), Some("jb outer_head")),
            ],
        ),
        (
            "exit".to_string(),
            vec![
                i_instr("sub", &[op_reg("R10"), op_reg("R14")], None, None),
                i_instr("sbb", &[op_reg("R11"), op_reg("R13")], None, None),
                i_instr("halt", &[], None, None),
            ],
        ),
    ];
    let mut seeds = BTreeMap::new();
    seeds.insert("R13".to_string(), "L13".to_string());
    seeds.insert("R14".to_string(), "L14".to_string());
    seeds.insert("R15".to_string(), "L15".to_string());
    seeds.insert("rsi".to_string(), "RSI0".to_string());
    let program = Program::new(blocks, "outer_head", seeds, "cf_in")?;
    let invariant = Invariant::new("class-A carried window", "R13", "R14", "R15");
    let old_cut = program.find("mov", &[op_reg("R14"), op_reg("R15")])?;
    let later_cut = program.find("jb", &[])?;
    Ok(Model {
        program,
        invariant,
        old_cut,
        later_cut,
    })
}

pub fn negative_control() -> Result<(Program, Invariant, Vec<usize>), PlacementError> {
    let blocks = vec![
        (
            "entry".to_string(),
            vec![
                i_instr("cmp", &[op_reg("r10"), op_reg("rdi")], None, None),
                i_instr("jb", &[], Some("left"), Some("jb left")),
            ],
        ),
        (
            "right".to_string(),
            vec![
                i_instr("add", &[op_reg("R13"), op_reg("R14")], None, None),
                i_instr("jmp", &[], Some("done"), Some("jmp done")),
            ],
        ),
        (
            "left".to_string(),
            vec![
                i_instr("sub", &[op_reg("R13"), op_reg("R14")], None, None),
                i_instr("jmp", &[], Some("done"), Some("jmp done")),
            ],
        ),
        ("done".to_string(), vec![i_instr("halt", &[], None, None)]),
    ];
    let mut seeds = BTreeMap::new();
    seeds.insert("R13".to_string(), "L13".to_string());
    seeds.insert("R14".to_string(), "L14".to_string());
    seeds.insert("R15".to_string(), "L15".to_string());
    let program = Program::new(blocks, "entry", seeds, "cf_in")?;
    let invariant = Invariant::new("negative control", "R13", "R14", "R15");
    let candidates = vec![
        program.find("add", &[op_reg("R13"), op_reg("R14")])?,
        program.find("sub", &[op_reg("R13"), op_reg("R14")])?,
    ];
    Ok((program, invariant, candidates))
}

fn print_residuals(model: &Model) -> Result<(), PlacementError> {
    println!("== class-A model ==");
    println!(
        "entry: n{} {}",
        model.program.entry_uid,
        model.program.label(model.program.entry_uid)
    );
    println!(
        "exit:  n{} {}",
        model.program.exit_uid,
        model.program.label(model.program.exit_uid)
    );
    println!(
        "invariant: a13b={}, a14b={}, expected high word={} (carried window = RADIX*(a14b) + a13b; the residual below is the inner RADIX factor)",
        model.invariant.low_word,
        model.invariant.high_word,
        model.invariant.expected_high
    );
    println!();
    let old = placement::residual(&model.program, model.old_cut, &model.invariant)?;
    println!("old proof cut (before the promotion mov r14,r15)");
    println!("  {}", old.describe());
    println!();
    let later = placement::residual(&model.program, model.later_cut, &model.invariant)?;
    println!("later cut (after the promotion mov r14,r15)");
    println!("  {}", later.describe());
    println!();
    Ok(())
}

fn print_selection(model: &Model) -> Result<placement::PlacementResult, PlacementError> {
    println!("== cut evaluation (select_cut) ==");
    let result = placement::select_cut(&model.program, &model.invariant, None, None, None, true)?;
    for (uid, label, status) in &result.evaluated {
        let marker = if *uid == result.selected.cut {
            "->"
        } else {
            "  "
        };
        println!("{} n{:<2} {:<52} {}", marker, uid, label, status);
    }
    println!();
    println!(
        "selected cut: n{} {}",
        result.selected.cut, result.selected.label
    );
    let admissible_count = result
        .evaluated
        .iter()
        .filter(|(_, _, status)| status.starts_with("admissible"))
        .count();
    println!(
        "reason: fewest residual monomials ({}) among {} admissible cuts; ties broken by program order",
        result.selected.monomials, admissible_count
    );
    println!();
    Ok(result)
}

fn print_obligations(
    model: &Model,
    result: &placement::PlacementResult,
) -> Result<(), PlacementError> {
    println!("== obligations ==");
    for obligation in
        placement::check_obligations(&model.program, &model.invariant, result.selected.cut)?
    {
        println!(
            "{:<14} {:<11} {}",
            obligation.name, obligation.status, obligation.detail
        );
    }
    println!();
    Ok(())
}

fn print_negative_control() -> Result<(), PlacementError> {
    println!("== negative control: no cut intercepts all paths ==");
    let (program, invariant, candidates) = negative_control()?;
    for uid in &candidates {
        println!("candidate n{} {}", uid, program.label(*uid));
    }
    match placement::select_cut(&program, &invariant, Some(&candidates), None, None, true) {
        Err(PlacementError::SelectionRefused(message)) => {
            println!("selection refused: {message}");
        }
        Err(error) => {
            println!("selection refused (PlacementError): {error}");
        }
        Ok(_) => {}
    }
    println!();
    Ok(())
}

pub fn run() -> i32 {
    let model = match class_a_program() {
        Ok(model) => model,
        Err(error) => {
            eprintln!("placement demo failed: {error}");
            return 1;
        }
    };
    if let Err(error) = print_residuals(&model) {
        eprintln!("placement demo failed: {error}");
        return 1;
    }
    let result = match print_selection(&model) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("placement demo failed: {error}");
            return 1;
        }
    };
    if result.selected.cut != model.later_cut {
        println!(
            "UNEXPECTED: selected n{}, expected the later cut n{}",
            result.selected.cut, model.later_cut
        );
        return 1;
    }
    if let Err(error) = print_obligations(&model, &result) {
        eprintln!("placement demo failed: {error}");
        return 1;
    }
    if let Err(error) = print_negative_control() {
        eprintln!("placement demo failed: {error}");
        return 1;
    }
    println!("== boundary ==");
    println!(
        "development prototype over a hand-built abstract model derived from the XCII.483/XCII.492 receipt. It does not construct a proof, does not run the kernel and does not change coverage."
    );
    0
}

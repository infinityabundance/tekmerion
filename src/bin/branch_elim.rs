//! `branch_elim` — bounded native T11.134.14 stage-B branch-dump elimination
//! experiment. Diagnostic only; not on the verdict path. Reads a committed
//! branch dump and never writes a file.

use std::path::Path;
use std::process::ExitCode;

use tekmerion::tools::big_math::BigInt;
use tekmerion::tools::branch_explain::{
    render_branch_elimination_human, run_branch_elimination_experiment, EliminationConfig,
    EliminationMode,
};
use tekmerion::tools::json;

fn usage() -> String {
    "usage: branch_elim <dump-path> [--mode rows|affine|modular|joint|infeasibility|paired|conflict|mask] [--max-rounds N] [--include-fixed-rows] [--include-propagation] [--round-zero-dump-residual] [--include-nonbitval-binary] [--no-joint-pin-forcing] [--no-joint-flag-splits] [--no-joint-word-rows] [--max-basis N] [--max-new-rows N] [--max-total-rows N] [--modulus N] [--human]\n".to_string()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{}", usage());
        return ExitCode::from(if args.is_empty() { 2 } else { 0 });
    }
    let mut path: Option<String> = None;
    let mut config = EliminationConfig::default();
    let mut human = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--mode" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("branch_elim: --mode requires rows|affine|modular");
                    return ExitCode::from(2);
                };
                config.mode = match value.as_str() {
                    "rows" | "rows_homogeneous" => EliminationMode::RowsHomogeneous,
                    "affine" | "residual_affine" => EliminationMode::ResidualAffine,
                    "modular" | "modular_closure" => EliminationMode::ModularClosure,
                    "joint" | "joint_binary" => EliminationMode::JointBinary,
                    "infeasibility" | "linear_infeasibility" => {
                        EliminationMode::LinearInfeasibility
                    }
                    "paired" | "paired_carry" => EliminationMode::PairedCarry,
                    "conflict" | "conflict_generalisation" | "generalised" => {
                        EliminationMode::ConflictGeneralisation
                    }
                    "wc" | "wc_mirror" | "word_congruence" => EliminationMode::WcMirror,
                    "mask" | "mask_semantics" => EliminationMode::MaskSemantics,
                    other => {
                        eprintln!("branch_elim: unknown mode {other}");
                        return ExitCode::from(2);
                    }
                };
                index += 2;
            }
            "--max-rounds" => {
                let Some(value) = args.get(index + 1).and_then(|v| v.parse::<usize>().ok()) else {
                    eprintln!("branch_elim: --max-rounds requires a nonnegative integer");
                    return ExitCode::from(2);
                };
                config.max_rounds = value;
                index += 2;
            }
            "--include-fixed-rows" => {
                config.include_fixed_rows = true;
                index += 1;
            }
            "--include-propagation" => {
                config.include_propagation = true;
                config.include_fixed_rows = true;
                index += 1;
            }
            "--round-zero-dump-residual" => {
                config.round_zero_uses_dump_residual = true;
                index += 1;
            }
            "--include-nonbitval-binary" => {
                config.binary_target_includes_non_bitval = true;
                index += 1;
            }
            "--no-joint-pin-forcing" => {
                config.joint_pin_forcing = false;
                index += 1;
            }
            "--no-joint-flag-splits" => {
                config.joint_flag_splits = false;
                index += 1;
            }
            "--no-joint-word-rows" => {
                config.joint_derive_word_rows = false;
                index += 1;
            }
            "--max-basis" => {
                let Some(value) = args.get(index + 1).and_then(|v| v.parse::<usize>().ok()) else {
                    eprintln!("branch_elim: --max-basis requires a nonnegative integer");
                    return ExitCode::from(2);
                };
                config.max_basis_per_round = value;
                config.max_basis_emitted = value;
                index += 2;
            }
            "--max-new-rows" => {
                let Some(value) = args.get(index + 1).and_then(|v| v.parse::<usize>().ok()) else {
                    eprintln!("branch_elim: --max-new-rows requires a nonnegative integer");
                    return ExitCode::from(2);
                };
                config.max_new_rows_per_round = value;
                index += 2;
            }
            "--modulus" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("branch_elim: --modulus requires a positive decimal integer");
                    return ExitCode::from(2);
                };
                match BigInt::from_decimal(value) {
                    Some(m) if m.sign() > 0 => config.modulus_override = Some(m),
                    _ => {
                        eprintln!("branch_elim: --modulus requires a positive decimal integer");
                        return ExitCode::from(2);
                    }
                }
                index += 2;
            }
            "--max-total-rows" => {
                let Some(value) = args.get(index + 1).and_then(|v| v.parse::<usize>().ok()) else {
                    eprintln!("branch_elim: --max-total-rows requires a nonnegative integer");
                    return ExitCode::from(2);
                };
                config.max_total_rows = value;
                index += 2;
            }
            "--human" => {
                human = true;
                index += 1;
            }
            other if other.starts_with('-') => {
                eprintln!("branch_elim: unknown option {other}");
                return ExitCode::from(2);
            }
            other => {
                if path.replace(other.to_string()).is_some() {
                    eprintln!("branch_elim: accepts one dump path");
                    return ExitCode::from(2);
                }
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    };
    match run_branch_elimination_experiment(Path::new(&path), &config) {
        Ok(doc) => {
            if human {
                print!("{}", render_branch_elimination_human(&doc));
            } else {
                println!("{}", json::encode_pretty(&doc, 2));
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("branch_elim: {} ({})", error.message, error.reason_code);
            ExitCode::from(1)
        }
    }
}

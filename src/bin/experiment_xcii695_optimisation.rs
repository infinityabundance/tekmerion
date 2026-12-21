//! `experiment_xcii695_optimisation` — native port of
//! `research/experiments/xcii695/optimisation.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::xcii695_reports::run_optimisation_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

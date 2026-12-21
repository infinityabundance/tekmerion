//! `experiment_xcii695_scaling` — native port of
//! `research/experiments/xcii695/scaling.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::xcii695_reports::run_scaling_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

//! `experiment_xcii703_run_sweep` — native port of
//! `research/experiments/xcii703/run_sweep.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::xcii703::run_sweep_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

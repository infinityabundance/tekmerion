//! `experiment_xcii664_run_sweep` — native port of
//! `research/experiments/xcii664/run_sweep.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    let code = tekmerion::tools::xcii664_sweep::run_cli(&argv, &root);
    ExitCode::from(code.clamp(0, 255) as u8)
}

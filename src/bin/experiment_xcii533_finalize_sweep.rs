//! Native port of `research/experiments/xcii533/finalize_sweep.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    ExitCode::from(tekmerion::tools::xcii533_finalize_sweep::run_cli(&argv, &root).clamp(0, 255) as u8)
}

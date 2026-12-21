//! Native port of `research/experiments/xcii555/freeze_run.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    ExitCode::from(tekmerion::tools::xcii555_freeze::run_cli(&argv, &root).clamp(0, 255) as u8)
}

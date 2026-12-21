//! Native port of `research/experiments/xcii555/evidence/verify_perm.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    ExitCode::from(tekmerion::tools::xcii555_verify_perm::run_cli(&argv, &root).clamp(0, 255) as u8)
}

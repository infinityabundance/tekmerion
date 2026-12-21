//! `experiment_xcii672_run_part_b` — native port of
//! `research/experiments/xcii672/run_part_b.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    let code = tekmerion::tools::xcii672_part_b::run_cli(&argv, &root);
    ExitCode::from(code.clamp(0, 255) as u8)
}

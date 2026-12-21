//! `experiment_xcii684_recheck_reserve_scope` — native port of
//! `research/experiments/xcii684/recheck_reserve_scope.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    let code = tekmerion::tools::xcii684_recheck::run_cli(&argv, &root);
    ExitCode::from(code.clamp(0, 255) as u8)
}

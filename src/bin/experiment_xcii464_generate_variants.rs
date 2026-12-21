//! `experiment_xcii464_generate_variants` — native port of
//! `research/experiments/xcii464/generate_variants.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    let code = tekmerion::tools::generate_variants::run_cli(&argv, &root);
    ExitCode::from(code.clamp(0, 255) as u8)
}

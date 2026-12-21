//! `experiment_xcii666_generate_cmadd_variants` — native port of
//! `research/experiments/xcii666/generate_cmadd_variants.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    let code = tekmerion::tools::xcii666_generate::run_cli(&argv, &root);
    ExitCode::from(code.clamp(0, 255) as u8)
}

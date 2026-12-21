//! `experiment_xcii669_generate_madd_variants` — native port of
//! `research/experiments/xcii669/generate_madd_variants.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    let code = tekmerion::tools::xcii669_generate::run_cli(&argv, &root);
    ExitCode::from(code.clamp(0, 255) as u8)
}

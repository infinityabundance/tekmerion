//! `experiment_xcii703_reemit_variants` — native port of
//! `research/experiments/xcii703/reemit_variants.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::xcii703::run_reemit_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

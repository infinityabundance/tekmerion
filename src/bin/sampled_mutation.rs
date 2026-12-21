//! `sampled_mutation` native CLI (T11.131.6e port of `tools/sampled_mutation.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::sampled_mutation::run_cli(&argv).clamp(0, 255) as u8)
}

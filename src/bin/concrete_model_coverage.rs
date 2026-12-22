//! `concrete_model_coverage` native CLI (T11.121.7).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::concrete_model_coverage::run_cli(&argv).clamp(0, 255) as u8)
}

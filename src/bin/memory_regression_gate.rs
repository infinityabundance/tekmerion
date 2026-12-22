//! `memory_regression_gate` native CLI (T11.124.11). **Not on the verdict path.**

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::memory_regression_gate::run_cli(&args).clamp(0, 255) as u8)
}

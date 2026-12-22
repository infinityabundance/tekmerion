//! `adversarial_path_matrix` native CLI (T11.120.15).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::adversarial_path_matrix::run_cli(&argv).clamp(0, 255) as u8)
}

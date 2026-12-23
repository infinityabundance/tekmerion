//! `decision_0036_audit` native CLI (T11.136.14).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::decision_0036_audit::run_cli(&argv).clamp(0, 255) as u8)
}

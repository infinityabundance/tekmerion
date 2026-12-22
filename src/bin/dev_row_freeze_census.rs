//! `dev_row_freeze_census` native CLI (T11.120.7).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::dev_row_freeze_census::run_cli(&argv).clamp(0, 255) as u8)
}

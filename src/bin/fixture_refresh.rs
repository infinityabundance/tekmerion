//! `fixture_refresh` native CLI (T11.136.7).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::fixture_refresh::run_cli(&argv).clamp(0, 255) as u8)
}

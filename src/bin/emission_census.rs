//! `emission_census` native CLI (T11.131.6 port of `tools/emission_census.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::emission_census::run_cli(&argv).clamp(0, 255) as u8)
}

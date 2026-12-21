//! `reserve_populations` native CLI (T11.131.6e port of `tools/reserve_populations.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::reserve_populations::run_cli(&argv).clamp(0, 255) as u8)
}

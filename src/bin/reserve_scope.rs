//! `reserve_scope` native CLI (T11.131.6b port of `tools/reserve_scope.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::reserve_scope::run_cli(&argv).clamp(0, 255) as u8)
}

//! `session_budget` native CLI (T11.131.7a port of
//! `tools/session_budget.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::session_budget::run_cli(&argv).clamp(0, 255) as u8)
}

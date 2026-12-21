//! `spec_go_addmulvvw_oracle` native CLI (T11.131.7i port of
//! `research/specs/go_addmulvvw_oracle.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::go_addmulvvw_oracle::run_cli(&argv).clamp(0, 255) as u8)
}

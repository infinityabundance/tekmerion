//! `spec_godiff_compare` native CLI (T11.131.7i port of
//! `research/specs/godiff/compare.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::godiff_compare::run_cli(&argv).clamp(0, 255) as u8,
    )
}

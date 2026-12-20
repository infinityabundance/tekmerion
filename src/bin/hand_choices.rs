//! `hand_choices` native CLI (T11.131.7a port of `tools/hand_choices.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::hand_choices::run_cli(&argv).clamp(0, 255) as u8)
}

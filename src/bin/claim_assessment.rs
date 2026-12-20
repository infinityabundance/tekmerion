//! `claim_assessment` — native CLI for typed claim assessment
//! (T11.131.2a port of `tools/claim_assessment.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::claim_assessment::run_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

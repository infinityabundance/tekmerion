//! `sealed_spend_gate` native CLI (T11.131.6b port of
//! `tools/sealed_spend_gate.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::sealed_spend_gate::run_cli(&argv).clamp(0, 255) as u8)
}

//! `supersession` — native CLI for machine-readable evidence supersession
//! (T11.131.2a port of `tools/supersession.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::supersession::run_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

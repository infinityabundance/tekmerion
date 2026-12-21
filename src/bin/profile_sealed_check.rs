//! `profile_sealed_check` native CLI (T11.131.6f port of
//! `tools/profile_sealed_check.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::profile_sealed_check::run_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

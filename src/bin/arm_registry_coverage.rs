//! `arm_registry_coverage` native CLI (T11.131.6 port of
//! `tools/arm_registry_coverage.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::arm_registry_coverage::run_cli(&argv).clamp(0, 255) as u8)
}

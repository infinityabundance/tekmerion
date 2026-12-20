//! `frozen_artifact` native CLI (T11.131.6b port of
//! `tools/frozen_artifact.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::frozen_artifact::run_cli(&argv).clamp(0, 255) as u8)
}

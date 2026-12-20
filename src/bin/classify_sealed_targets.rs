//! `classify_sealed_targets` native CLI (T11.131.6b port of
//! `tools/classify_sealed_targets.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::classify_sealed_targets::run_cli(&argv).clamp(0, 255) as u8)
}

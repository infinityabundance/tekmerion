//! `sealed_clean_capture` native CLI (T11.131.6g port of
//! `tools/sealed_clean_capture.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::sealed_clean_capture::run_cli(&argv).clamp(0, 255) as u8)
}

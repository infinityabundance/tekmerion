//! `sealed_capture_binding` native CLI (T11.131.6g port of
//! `tools/sealed_capture_binding.sh`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::sealed_capture_binding::run_cli(&argv).clamp(0, 255) as u8)
}

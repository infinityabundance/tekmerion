//! `rate_confidence_report` native CLI (T11.131.7b port of
//! `tools/rate_confidence_report.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::rate_confidence_report::run_cli(&argv).clamp(0, 255) as u8)
}

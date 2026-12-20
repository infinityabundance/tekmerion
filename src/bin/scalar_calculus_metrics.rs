//! `scalar_calculus_metrics` native CLI (T11.131.7a port of
//! `tools/scalar_calculus_metrics.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::scalar_calculus_metrics::run_cli(&argv).clamp(0, 255) as u8)
}

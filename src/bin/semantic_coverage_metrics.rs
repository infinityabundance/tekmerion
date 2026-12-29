//! `semantic_coverage_metrics` native CLI (T11.139.22).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::semantic_coverage_metrics::run_cli(&argv).clamp(0, 255) as u8,
    )
}

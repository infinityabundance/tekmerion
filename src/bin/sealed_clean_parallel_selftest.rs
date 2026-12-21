//! `sealed_clean_parallel_selftest` native CLI (T11.131.6g port of
//! `tools/sealed_clean_parallel_selftest.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::sealed_clean_parallel_selftest::run_cli(&argv).clamp(0, 255) as u8,
    )
}

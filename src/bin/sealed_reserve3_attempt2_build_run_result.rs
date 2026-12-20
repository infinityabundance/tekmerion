//! `sealed_reserve3_attempt2_build_run_result` native CLI (T11.131.6 port of
//! `research/sealed/reserve3/attempt2/build_run_result.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::sealed_run_result::attempt2_build_run_result_run_cli(&argv)
            .clamp(0, 255) as u8,
    )
}

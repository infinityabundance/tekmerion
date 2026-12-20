//! `sealed_reserve3_attempt2_void_attempt1` native CLI (T11.131.6 port of
//! `research/sealed/reserve3/attempt2/void_attempt1.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::sealed_spend::void_attempt1_run_cli(&argv).clamp(0, 255) as u8)
}

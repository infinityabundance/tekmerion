//! `sealed_reserve3_attempt2_apply_spend_attempt2` native CLI (T11.131.6 port of
//! `research/sealed/reserve3/attempt2/apply_spend_attempt2.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::sealed_spend::attempt2_apply_spend_run_cli(&argv).clamp(0, 255) as u8,
    )
}

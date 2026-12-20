//! `sealed_population3_select_population3` native CLI (T11.131.6b port of
//! `research/sealed/population3/select_population3.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::sealed_population3_select::run_cli(&argv).clamp(0, 255) as u8)
}

//! `sealed_reserve1_select_reserve1` native CLI (T11.131.6 port of
//! `research/sealed/reserve1/select_reserve1.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::sealed_select::select_reserve1_run_cli(&argv).clamp(0, 255) as u8,
    )
}

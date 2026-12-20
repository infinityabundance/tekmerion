//! `sealed_reserve2_select_reserve2` native CLI (T11.131.6 port of
//! `research/sealed/reserve2/select_reserve2.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::sealed_select::select_reserve2_run_cli(&argv).clamp(0, 255) as u8,
    )
}

//! `oracle_parity` — frozen Python oracle freeze guard and exhaustive
//! recorded-input differential replay harness (T11.132.1-T11.132.3).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::oracle_parity::run_cli(&argv).clamp(0, 255) as u8)
}

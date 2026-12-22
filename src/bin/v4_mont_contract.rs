//! `v4_mont_contract` native CLI (T11.118.9).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::v4_mont_contract::run_cli(&argv).clamp(0, 255) as u8)
}

//! `port_acceptance` native CLI: migration acceptance and retirement matrix
//! generator (T11.132.4).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::port_acceptance::run_cli(&args).clamp(0, 255) as u8)
}

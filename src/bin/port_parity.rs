//! `port_parity` native CLI: deterministic native-derived Rust port parity
//! matrix generator and checker (T11.131.9). Not on the verdict path.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::port_parity::run_cli(&args).clamp(0, 255) as u8)
}

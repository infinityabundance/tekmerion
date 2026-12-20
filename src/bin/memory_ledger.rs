//! `memory_ledger` native CLI (T11.131.3 port).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::memory_ledger::run(&args).clamp(0, 255) as u8)
}

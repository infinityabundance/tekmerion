//! `memory_reduction_ledger` native CLI (T11.124.13). **Not on the verdict path.**

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::memory_reduction_ledger::run_cli(&args).clamp(0, 255) as u8,
    )
}

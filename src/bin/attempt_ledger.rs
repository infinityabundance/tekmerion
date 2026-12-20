//! `attempt_ledger` native CLI (T11.131.6c port of `tools/attempt_ledger.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::attempt_ledger::run_cli(&argv).clamp(0, 255) as u8)
}

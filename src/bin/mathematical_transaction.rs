//! `mathematical_transaction` native CLI (T11.131.4 port of
//! `tools/mathematical_transaction.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::mathematical_transaction::run(&args).clamp(0, 255) as u8)
}

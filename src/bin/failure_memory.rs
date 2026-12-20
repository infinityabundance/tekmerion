//! `failure_memory` native CLI (T11.131.7b port of `tools/failure_memory.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::failure_memory::run_cli(&argv).clamp(0, 255) as u8)
}

//! `doctrine_progress` native CLI (T11.131.3 port of `tools/doctrine_progress.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::doctrine_progress::run(&args).clamp(0, 255) as u8)
}

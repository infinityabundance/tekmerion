//! `library_trust_guard` native CLI (T11.131.5 port of
//! `tools/library_trust_guard.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::library_trust_guard::run_cli(&args).clamp(0, 255) as u8)
}

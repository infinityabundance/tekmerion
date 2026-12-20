//! `conservation_digests` native CLI (T11.131.7a port of
//! `tools/conservation_digests.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::conservation_digests::run_cli(&argv).clamp(0, 255) as u8)
}

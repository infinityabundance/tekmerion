//! `reserve_v4_metadata` native CLI (T11.131.6c port of
//! `tools/reserve_v4_metadata.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::reserve_v4_metadata::run_cli(&argv).clamp(0, 255) as u8)
}

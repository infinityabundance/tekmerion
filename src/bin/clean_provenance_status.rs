//! `clean_provenance_status` native CLI (T11.131.6c port of
//! `tools/clean_provenance_status.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::clean_provenance_status::run_cli(&argv).clamp(0, 255) as u8)
}

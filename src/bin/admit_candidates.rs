//! `admit_candidates` native CLI (T11.138 sanctioned transactional admission).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::admit_candidates::run_cli(&args).clamp(0, 255) as u8)
}

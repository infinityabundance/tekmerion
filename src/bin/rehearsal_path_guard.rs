//! `rehearsal_path_guard` native CLI (T11.120.3).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::rehearsal_path_guard::run_cli(&argv).clamp(0, 255) as u8)
}

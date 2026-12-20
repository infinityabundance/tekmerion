//! `commit_attribution` native CLI (T11.131.5 port of
//! `tools/commit_attribution.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::commit_attribution::run_cli(&args).clamp(0, 255) as u8)
}

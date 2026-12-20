//! `commit_subject_check` native CLI (T11.131.5 port of
//! `tools/commit_subject_check.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::commit_subject_check::run_cli(&args).clamp(0, 255) as u8)
}

//! `todo_split` native CLI (T11.131.5 port of `tools/todo_split.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::todo_split::run_cli(&args).clamp(0, 255) as u8)
}

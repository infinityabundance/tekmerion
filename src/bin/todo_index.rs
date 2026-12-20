//! `todo_index` native CLI (T11.131.5 port of `tools/todo_index.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::todo_index::run_cli(&args).clamp(0, 255) as u8)
}

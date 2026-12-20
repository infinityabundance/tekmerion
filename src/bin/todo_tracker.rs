//! `todo_tracker` — native Rust port of `dev/todo_tracker/tracker.py`
//! (T11.131.7e). Standalone development-only observer.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::dev_todo_tracker_tracker::run_cli(&argv).clamp(0, 255) as u8)
}

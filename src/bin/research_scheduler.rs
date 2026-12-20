//! `research_scheduler` — native Rust port of
//! `dev/research_scheduler/schedule.py` (T11.131.7e). Advisory only.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::dev_research_scheduler_schedule::run_cli(&argv).clamp(0, 255) as u8,
    )
}

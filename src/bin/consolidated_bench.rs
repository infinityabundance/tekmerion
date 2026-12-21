//! `consolidated_bench` native CLI: bounded consolidated-system benchmark
//! against the retained Python prototypes (T11.132.7).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::consolidated_bench::run_cli(&args).clamp(0, 255) as u8)
}

//! `failed_construction_benchmark` native CLI (T11.131.4 port of
//! `tools/failed_construction_benchmark.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::failed_construction_benchmark::run(&args).clamp(0, 255) as u8)
}

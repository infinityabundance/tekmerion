//! `incremental_dsfb_bench` native CLI (T11.131.7b port of
//! `tools/incremental_dsfb_bench.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::incremental_dsfb_bench::run_cli(&argv).clamp(0, 255) as u8)
}

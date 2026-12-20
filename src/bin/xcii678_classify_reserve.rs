//! `xcii678_classify_reserve` native CLI (T11.131.6b port of
//! `research/experiments/xcii678/classify_reserve.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::classify_reserve::run_cli(&argv).clamp(0, 255) as u8)
}

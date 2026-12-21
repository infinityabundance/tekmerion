//! `receipts_check53leaves` native CLI (T11.131.7i port of
//! `research/receipts/t11_126_11-measurements/check53leaves.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::receipts_dfs::run_check53(&argv).clamp(0, 255) as u8)
}

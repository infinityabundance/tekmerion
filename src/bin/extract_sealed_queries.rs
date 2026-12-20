//! `extract_sealed_queries` native CLI (T11.131.6b port of
//! `tools/extract_sealed_queries.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::sealed_query_extract::run_cli(&argv).clamp(0, 255) as u8)
}

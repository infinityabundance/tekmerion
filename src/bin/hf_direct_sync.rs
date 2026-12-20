//! `hf_direct_sync` native CLI (T11.131.5 port of `tools/hf_direct_sync.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::hf_direct_sync::run_cli(&args).clamp(0, 255) as u8)
}

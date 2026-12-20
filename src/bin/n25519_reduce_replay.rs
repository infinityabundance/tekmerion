//! `n25519_reduce_replay` native CLI (T11.131.7a port of
//! `tools/n25519_reduce_replay.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::n25519_reduce_replay::run_cli(&argv).clamp(0, 255) as u8)
}

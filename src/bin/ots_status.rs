//! `ots_status` native CLI (T11.131.3 port of `tools/ots_status.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::ots_status::run(&args).clamp(0, 255) as u8)
}

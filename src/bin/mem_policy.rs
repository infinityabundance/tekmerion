//! `mem_policy` native CLI (T11.131.3 port of `tools/mem_policy.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::mem_policy::run(&args).clamp(0, 255) as u8)
}

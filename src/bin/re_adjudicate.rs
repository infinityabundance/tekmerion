//! `re_adjudicate` native CLI (T11.131.5 port of `tools/re_adjudicate.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::re_adjudicate::run_cli(&args).clamp(0, 255) as u8)
}

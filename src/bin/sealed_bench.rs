//! `sealed_bench` native CLI (T11.131.6f port of `tools/sealed_bench.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::sealed_bench::run_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

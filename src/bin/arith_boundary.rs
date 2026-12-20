//! `arith_boundary` — native Rust port of `tools/arith_boundary.py` (T11.131.7e).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::arith_boundary::run_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

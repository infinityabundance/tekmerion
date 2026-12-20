//! `dev_e2e_demo` — native Rust port of `dev/e2e_demo/demo.py` (T11.131.7e).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::dev_e2e_demo_demo::run_cli(&argv).clamp(0, 255) as u8)
}

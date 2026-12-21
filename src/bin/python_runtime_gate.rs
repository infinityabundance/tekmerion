//! `python_runtime_gate` native CLI: refuse new Python runtime callers in
//! active hooks, scripts, CI and documentation commands (T11.131.8a).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::python_runtime_gate::run(&args).clamp(0, 255) as u8)
}

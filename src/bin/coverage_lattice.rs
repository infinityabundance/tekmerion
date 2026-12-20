//! `coverage_lattice` — native coverage lattice builder (T11.131.2a port of
//! `tools/coverage_lattice.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let code = tekmerion::tools::coverage_lattice::run_cli(&argv, &root);
    ExitCode::from(code.clamp(0, 255) as u8)
}

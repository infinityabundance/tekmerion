//! `dependency_closure` — native evidence-record completeness audit
//! (T11.131.2a port of `tools/dependency_closure.py`).
//!
//! `--substitution-control` is native and runs the tampered copy through the
//! native admission recomputation (T11.131.2b).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let code = tekmerion::tools::dependency_closure::run_cli(&argv, &root);
    ExitCode::from(code.clamp(0, 255) as u8)
}

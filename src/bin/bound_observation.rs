//! `bound_observation` — native forensic bound-observation rebuild
//! (T11.131.2a port of `tools/bound_observation_from_capture.py`).
//!
//! The full rebuild is native (T11.131.2b): no structured blocker and no
//! Python runtime dependency.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let code = tekmerion::tools::bound_observation::run_cli(&argv, &root);
    ExitCode::from(code.clamp(0, 255) as u8)
}

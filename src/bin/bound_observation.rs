//! `bound_observation` — native forensic bound-observation rebuild
//! (T11.131.2a port of `tools/bound_observation_from_capture.py`).
//!
//! The full rebuild returns an explicit structured blocker until the deferred
//! evidence_dimensions admission/identity code and gzip parity are ported
//! (T11.131.2b).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let code = tekmerion::tools::bound_observation::run_cli(&argv, &root);
    ExitCode::from(code.clamp(0, 255) as u8)
}

//! `evidence_dimensions` — native CLI port of `tools/evidence_dimensions.py`
//! (T11.131.2b). **No Python runtime dependency.**

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::evidence_dimensions::run_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

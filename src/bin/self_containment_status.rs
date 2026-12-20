//! `self_containment_status` native CLI (T11.131.6b port of
//! `tools/self_containment_status.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::self_containment_status::run_cli(&argv).clamp(0, 255) as u8)
}

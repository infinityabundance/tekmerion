//! `self_containment_replay` native CLI (T11.131.6f port of
//! `tools/self_containment_replay.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::self_containment_replay::run_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

//! `go_addmulvvw_freeze_gate` native CLI (T11.131.7a port of
//! `tools/go_addmulvvw_freeze_gate.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::go_addmulvvw_freeze_gate::run_cli(&argv).clamp(0, 255) as u8,
    )
}

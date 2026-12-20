//! `claim_range_check` — native commit-range claim audit
//! (T11.131.2a port of `tools/claim_range_check.py`).
//!
//! The default checker runs the native `commit_subject_check` in-process; an
//! explicit Python checker is refused and a native `--checker PATH` is accepted.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::claim_range_check::run_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

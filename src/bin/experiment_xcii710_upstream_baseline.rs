//! `experiment_xcii710_upstream_baseline` — native port of
//! `research/experiments/xcii710/upstream_baseline.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::xcii710_reports::run_upstream_baseline(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

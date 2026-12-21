//! `experiment_xcii713_report` — native port of
//! `research/experiments/xcii713/report.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::xcii713_report::run_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

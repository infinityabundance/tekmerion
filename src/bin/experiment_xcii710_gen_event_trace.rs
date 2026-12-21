//! `experiment_xcii710_gen_event_trace` — native port of
//! `research/experiments/xcii710/gen_event_trace.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::xcii710_reports::run_gen_event_trace(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

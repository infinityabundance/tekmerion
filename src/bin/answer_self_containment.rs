//! `answer_self_containment` native CLI (T11.131.6 port of
//! `tools/answer_self_containment.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::answer_self_containment::run_cli(&argv).clamp(0, 255) as u8)
}

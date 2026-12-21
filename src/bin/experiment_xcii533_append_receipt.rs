//! Native port of `research/experiments/xcii533/append_receipt.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    ExitCode::from(tekmerion::tools::xcii533_append_receipt::run_cli(&argv, &root).clamp(0, 255) as u8)
}

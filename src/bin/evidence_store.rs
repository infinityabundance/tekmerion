//! `evidence_store` native CLI (T11.131.4 port of `tools/evidence_store.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::evidence_store::run(&args).clamp(0, 255) as u8)
}

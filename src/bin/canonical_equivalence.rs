//! `canonical_equivalence` native CLI (T11.118.11).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::canonical_equivalence::run_cli(&argv).clamp(0, 255) as u8)
}

//! `discovery_build_manifest` native CLI (T11.131.7i port of
//! `tekmerion-discovery-001/build_manifest.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::discovery_build_manifest::run_cli(&argv).clamp(0, 255) as u8)
}

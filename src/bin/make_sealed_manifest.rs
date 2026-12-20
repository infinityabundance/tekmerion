//! `make_sealed_manifest` native CLI (T11.131.6b port of
//! `tools/make_sealed_manifest.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::sealed_manifest_build::run_cli(&argv).clamp(0, 255) as u8)
}

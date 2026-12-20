//! `variant_target_manifest` native CLI (T11.131.6c port of
//! `tools/variant_target_manifest.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::variant_target_manifest::run_cli(&argv).clamp(0, 255) as u8)
}

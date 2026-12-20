//! `sealed_population2_build_artifacts` native CLI (T11.131.6 port of
//! `research/sealed/population2/build_artifacts.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::sealed_manifests::build_artifacts_run_cli(&argv).clamp(0, 255) as u8,
    )
}

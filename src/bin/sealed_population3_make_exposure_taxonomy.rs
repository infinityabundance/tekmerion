//! `sealed_population3_make_exposure_taxonomy` native CLI (T11.131.6 port of
//! `research/sealed/population3/make_exposure_taxonomy.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::sealed_manifests::make_exposure_taxonomy_run_cli(&argv).clamp(0, 255)
            as u8,
    )
}

//! `proof_dag_build` native CLI (T11.131.7a port of
//! `tools/proof_dag_build.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::proof_dag_build::run_cli(&argv).clamp(0, 255) as u8)
}

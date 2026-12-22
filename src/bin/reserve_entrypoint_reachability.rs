//! `reserve_entrypoint_reachability` native CLI (T11.118.18).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::reserve_entrypoint_reachability::run_cli(&argv).clamp(0, 255) as u8,
    )
}

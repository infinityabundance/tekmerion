//! `script_support` native CLI: small JSON/CSV helpers used by the migrated
//! active shell wrappers so they no longer invoke Python (T11.131.8a).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::script_support::run(&args).clamp(0, 255) as u8)
}

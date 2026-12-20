//! `go_addmulvvw_dims_check` native CLI (T11.131.7a port of
//! `tools/go_addmulvvw_dims_check.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::go_addmulvvw_dims_check::run_cli(&argv).clamp(0, 255) as u8,
    )
}

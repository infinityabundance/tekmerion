//! `sealed_reserve_generic_apply_spend` native CLI (T11.139 generic sealed
//! reserve spend accounting).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::sealed_spend::generic_apply_spend_run_cli(&argv).clamp(0, 255) as u8,
    )
}

//! `tekmerion_api` — the native Rust reference API CLI (T11.131.2a).
//!
//! Read-only, local, model-agnostic wrapper over the shipped assurance tools.
//! Every response is one canonical JSON envelope (`tekmerion.api-response/1`)
//! with the stable exit codes `0/1/2/3/4/5/70`. See
//! `src/tools/reference_api.rs` for the operation implementations and the
//! explicit structured blocker for `withholding.status` (T11.131.2b).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::reference_api::main_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

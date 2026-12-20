//! `failure_store` — native CLI for the content-addressed failure store
//! (T11.131.2a port of `dev/failure_store/store.py`).
//!
//! `seed-real` is native (`src/tools/failure_store_seed.rs`, T11.131.2b).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::failure_store::run_cli(&argv);
    ExitCode::from(code.clamp(0, 255) as u8)
}

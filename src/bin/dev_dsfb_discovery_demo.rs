//! `dev_dsfb_discovery_demo` — native Rust port of
//! `dev/dsfb_discovery/demo.py` (T11.131.7e).

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(tekmerion::tools::dev_dsfb_discovery_demo::run().clamp(0, 255) as u8)
}

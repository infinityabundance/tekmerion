//! `dev_assurance_lifecycle_demo` — native Rust port of
//! `dev/assurance_lifecycle/demo.py` (T11.131.7e).

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(tekmerion::tools::dev_assurance_lifecycle_demo::run().clamp(0, 255) as u8)
}

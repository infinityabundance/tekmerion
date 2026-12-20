//! `dev_invariant_placement_demo` — native Rust port of
//! `dev/invariant_placement/demo.py` (T11.131.7e).

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(tekmerion::tools::dev_invariant_placement_demo::run().clamp(0, 255) as u8)
}

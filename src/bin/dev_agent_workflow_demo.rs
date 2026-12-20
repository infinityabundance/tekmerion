//! `dev_agent_workflow_demo` — native Rust port of
//! `dev/agent_workflow_demo.py` (T11.131.7e).

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(tekmerion::tools::dev_agent_workflow_demo::run().clamp(0, 255) as u8)
}

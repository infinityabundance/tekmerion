use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::pending_repair_ledger::run_cli(&args).clamp(0, 255) as u8)
}

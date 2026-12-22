//! `certificate_families` native CLI (T11.124.8). **Not on the verdict path.**

use std::process::ExitCode;

use tekmerion::tools::certificate_families;
use tekmerion::tools::json;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--json" {
        if args.len() > 1 {
            eprintln!("certificate_families: unexpected arguments");
            return ExitCode::from(2);
        }
        return match certificate_families::build_report() {
            Ok(report) => {
                println!("{}", json::encode(&report));
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("certificate_families: REFUSED {error}");
                ExitCode::from(1)
            }
        };
    }
    match args[0].as_str() {
        "--check" => match certificate_families::build_report() {
            Ok(report) => {
                let totals = report.get("totals");
                let instances = totals
                    .and_then(|value| value.get_u64("transfer_instances"))
                    .unwrap_or(0);
                let refused = totals
                    .and_then(|value| value.get_bool("negative_checks_refused"))
                    .unwrap_or(false);
                println!(
                    "certificate_families: OK instances={instances} negative_checks_refused={refused}"
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("certificate_families: REFUSED {error}");
                ExitCode::from(1)
            }
        },
        "--help" | "-h" => {
            println!(
                "usage: certificate_families [--json] [--check]\n\
                 --json   emit deterministic family-stage ledger and generic transfer measurements (default)\n\
                 --check  require all transfers and negative refusals to succeed\n\
                 Not on the verdict path."
            );
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("certificate_families: unknown argument {other}");
            ExitCode::from(2)
        }
    }
}

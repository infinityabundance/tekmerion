//! EPI.06 CLI: enforce a sealed expected-lever contract against one log.
//!
//! usage: lever_contract <contract.json> <phase.correct>
//!
//! Prints one line per lever, then `LEVER_CONTRACT_OK` or
//! `LEVER_CONTRACT_FAIL <violations>` and exits non-zero on failure.

use std::path::PathBuf;
use std::process::ExitCode;

use tekmerion::episteme::lever::{check_contract, LeverContract};
use tekmerion::tools::json::parse;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.len() != 2 {
        eprintln!("usage: lever_contract <contract.json> <phase.correct>");
        return ExitCode::from(2);
    }
    let contract_path = PathBuf::from(&arguments[0]);
    let log_path = PathBuf::from(&arguments[1]);

    let bytes = match std::fs::read(&contract_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!(
                "LEVER_CONTRACT_FAIL cannot read {}: {error}",
                contract_path.display()
            );
            return ExitCode::FAILURE;
        }
    };
    let json = match parse(&bytes) {
        Ok(json) => json,
        Err(error) => {
            eprintln!(
                "LEVER_CONTRACT_FAIL {} is not JSON: {error}",
                contract_path.display()
            );
            return ExitCode::FAILURE;
        }
    };
    let contract = match LeverContract::from_json(&json) {
        Ok(contract) => contract,
        Err(error) => {
            eprintln!("LEVER_CONTRACT_FAIL contract is invalid: {error}");
            return ExitCode::FAILURE;
        }
    };
    let log = match std::fs::read_to_string(&log_path) {
        Ok(log) => log,
        Err(error) => {
            eprintln!(
                "LEVER_CONTRACT_FAIL cannot read {}: {error}",
                log_path.display()
            );
            return ExitCode::FAILURE;
        }
    };

    match check_contract(&contract, &log) {
        Ok(report) => {
            for expectation in &contract.expectations {
                let fires = report
                    .tally(&expectation.lever)
                    .map(|tally| tally.fires)
                    .unwrap_or(0);
                let skips = report
                    .tally(&expectation.lever)
                    .map(|tally| tally.skip_reasons.len())
                    .unwrap_or(0);
                println!(
                    "LEVER_CONTRACT {} fires={} skips={} min={} max={}",
                    expectation.lever,
                    fires,
                    skips,
                    expectation.min_fires,
                    expectation
                        .max_fires
                        .map(|max| max.to_string())
                        .unwrap_or_else(|| "none".into())
                );
            }
            if !report.undeclared.is_empty() {
                println!("LEVER_CONTRACT undeclared={}", report.undeclared.join(","));
            }
            println!("LEVER_CONTRACT_OK task={}", contract.task);
            ExitCode::SUCCESS
        }
        Err(violations) => {
            let rendered: Vec<String> = violations.iter().map(ToString::to_string).collect();
            eprintln!("LEVER_CONTRACT_FAIL {}", rendered.join(","));
            ExitCode::FAILURE
        }
    }
}

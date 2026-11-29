//! EPI.04 CLI: query a materialised evidence archive.
//!
//! usage: episteme_query <archive.json> <command> [argument]
//!
//! commands:
//!   comparable <benchmark>   records measured on that benchmark, negatives included
//!   negatives                every non-`Accepted` record
//!   hypothesis <id>          every record for a hypothesis
//!   environment <id>         every record measured in an environment
//!   latest                   the most recent record per hypothesis
//!   mechanisms               the registered mechanisms and their limitations
//!
//! The output is a report over stored evidence. It never edits the archive.

use std::process::ExitCode;

use tekmerion::episteme::{
    BenchmarkId, EnvironmentId, EvidenceStore, ExperimentRecord, HypothesisId, ObservationValue,
};
use tekmerion::tools::json::parse;

fn print_record(record: &ExperimentRecord) {
    println!(
        "RECORD {} verdict={} chronology={} benchmark={} parent={}",
        record.id,
        record.verdict.as_str(),
        if record.chronology.is_retrospective() {
            "retrospective"
        } else {
            "preregistered"
        },
        record.benchmark,
        record
            .parent
            .as_ref()
            .map(|parent| parent.to_string())
            .unwrap_or_else(|| "none".into())
    );
    println!("  hypothesis {}", record.hypothesis);
    println!("  prediction {}", record.prediction.statement);
    for observation in &record.observations {
        let value = match &observation.value {
            ObservationValue::Quantity(quantity) => format!("{quantity:?}"),
            ObservationValue::Text(text) => format!("{text:?}"),
        };
        println!(
            "  OBS {} kind={} value={} source={}",
            observation.id,
            observation.kind.as_str(),
            value,
            observation.source
        );
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.len() < 2 {
        eprintln!("usage: episteme_query <archive.json> <command> [argument]");
        return ExitCode::from(2);
    }
    let path = &arguments[0];
    let command = arguments[1].as_str();
    let argument = arguments.get(2).map(String::as_str);

    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("QUERY_FAIL cannot read {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let json = match parse(&bytes) {
        Ok(json) => json,
        Err(error) => {
            eprintln!("QUERY_FAIL {path} is not JSON: {error}");
            return ExitCode::FAILURE;
        }
    };
    let store = match EvidenceStore::from_json(&json) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("QUERY_FAIL {path} does not decode: {error}");
            return ExitCode::FAILURE;
        }
    };

    let records: Vec<&ExperimentRecord> = match (command, argument) {
        ("comparable", Some(benchmark)) => {
            let Ok(benchmark) = BenchmarkId::new(benchmark) else {
                eprintln!("QUERY_FAIL empty benchmark");
                return ExitCode::from(2);
            };
            store.comparable(&benchmark)
        }
        ("negatives", _) => store.negatives(),
        ("hypothesis", Some(hypothesis)) => {
            let Ok(hypothesis) = HypothesisId::new(hypothesis) else {
                eprintln!("QUERY_FAIL empty hypothesis");
                return ExitCode::from(2);
            };
            store.find_by_hypothesis(&hypothesis)
        }
        ("environment", Some(environment)) => {
            let Ok(environment) = EnvironmentId::new(environment) else {
                eprintln!("QUERY_FAIL empty environment");
                return ExitCode::from(2);
            };
            store.find_by_environment(&environment)
        }
        ("latest", _) => store
            .latest_by_hypothesis()
            .into_iter()
            .map(|(_, record)| record)
            .collect(),
        ("mechanisms", _) => {
            println!("MECHANISMS {}", store.mechanisms().count());
            for mechanism in store.mechanisms() {
                println!("MECHANISM {}", mechanism.name);
                for premise in &mechanism.applicability.premises {
                    println!("  PREMISE {premise}");
                }
                for limitation in &mechanism.applicability.limitations {
                    println!("  LIMITATION {limitation}");
                }
            }
            println!("QUERY_OK command=mechanisms");
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("QUERY_FAIL unknown command {command:?}");
            return ExitCode::from(2);
        }
    };

    println!("QUERY {} records={}", command, records.len());
    for record in &records {
        print_record(record);
    }
    println!("QUERY_OK command={command}");
    ExitCode::SUCCESS
}

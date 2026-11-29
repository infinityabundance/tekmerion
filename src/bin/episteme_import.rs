//! EPI.01 CLI: import the historical receipt corpus into a typed evidence
//! archive.
//!
//! usage: episteme_import [<repo-root> [<out-json>]]
//!
//! Defaults: the current directory, and `research/evidence/historical.json`.
//!
//! The output is deterministic and content-addressed, so re-running over an
//! unchanged corpus rewrites an identical file. Every line this tool prints is a
//! report line, not a claim: the claims are the observations in the archive.

use std::path::PathBuf;
use std::process::ExitCode;

use tekmerion::episteme::{import_historical, EvidenceStore};
use tekmerion::tools::json::{encode, parse};

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let root = arguments
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let out = arguments
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("research/evidence/historical.json"));

    let mut store = match std::fs::read(&out) {
        Ok(bytes) if !bytes.is_empty() => {
            let value = match parse(&bytes) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("EPI_IMPORT_FAIL {} is not JSON: {error}", out.display());
                    return ExitCode::FAILURE;
                }
            };
            match EvidenceStore::from_json(&value) {
                Ok(store) => store,
                Err(error) => {
                    eprintln!("EPI_IMPORT_FAIL {} does not decode: {error}", out.display());
                    return ExitCode::FAILURE;
                }
            }
        }
        _ => EvidenceStore::new(),
    };
    let report = match import_historical(&root, &mut store) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("EPI_IMPORT_FAIL {error}");
            return ExitCode::FAILURE;
        }
    };

    for outcome in &report.outcomes {
        println!(
            "IMPORT {} {} {}",
            outcome.status.as_str(),
            if outcome.appended {
                "appended"
            } else {
                "existing"
            },
            outcome.experiment
        );
    }
    for unresolved in &report.unresolved {
        println!("IMPORT Unresolved skipped {}", unresolved.experiment);
        println!(
            "IMPORT_REASON {} {}",
            unresolved.experiment, unresolved.reason
        );
    }

    if let Some(parent) = out.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            eprintln!(
                "EPI_IMPORT_FAIL cannot create {}: {error}",
                parent.display()
            );
            return ExitCode::FAILURE;
        }
    }
    let encoded = encode(&store.to_json());
    if let Err(error) = std::fs::write(&out, encoded.as_bytes()) {
        eprintln!("EPI_IMPORT_FAIL cannot write {}: {error}", out.display());
        return ExitCode::FAILURE;
    }

    println!(
        "EPI_IMPORT_OK records={} mechanisms={} appended={} mechanisms_appended={} unresolved={} head={} archive={}",
        store.len(),
        report.mechanisms_total,
        report.appended(),
        report.mechanisms_appended,
        report.unresolved.len(),
        store.journal_head(),
        out.display()
    );
    ExitCode::SUCCESS
}

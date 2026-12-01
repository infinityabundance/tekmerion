//! `obligations` — validate and summarise the evidence-driven obligation ledger.
//!
//! usage: `obligations [--registry <path>] [--json] [--verify [--root <dir>]]`
//!
//! The default registry is `research/obligations.json`. A registry that fails
//! validation prints `REGISTRY_INVALID <reason>` to stderr and exits non-zero.
//! A valid registry prints the derived summary; `--json` emits the same summary
//! as canonical JSON. Output is deterministic because the registry is id-sorted
//! and every map is ordered.
//!
//! With `--verify`, every digest-bound evidence entry is re-hashed against the
//! file under `--root` (default `.`). The command prints `VERIFY_OK` and exits 0
//! when no `SATISFIED` obligation is stale, else `VERIFY_STALE <n>` to stderr.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use tekmerion::obligations::{
    verify_evidence, EvidenceStatus, Registry, Summary, VerifyReport, STATES,
};
use tekmerion::tools::json::{encode, Json};

const DEFAULT_REGISTRY: &str = "research/obligations.json";

fn usage() -> &'static str {
    "usage: obligations [--registry <path>] [--json] [--verify [--root <dir>]]"
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut registry_path = DEFAULT_REGISTRY.to_string();
    let mut as_json = false;
    let mut verify = false;
    let mut root = ".".to_string();

    let mut position = 0;
    while position < arguments.len() {
        let argument = arguments[position].as_str();
        match argument {
            "--json" => as_json = true,
            "--verify" => verify = true,
            "--registry" => {
                position += 1;
                match arguments.get(position) {
                    Some(path) => registry_path = path.clone(),
                    None => {
                        eprintln!("{}", usage());
                        return ExitCode::from(2);
                    }
                }
            }
            "--root" => {
                position += 1;
                match arguments.get(position) {
                    Some(dir) => root = dir.clone(),
                    None => {
                        eprintln!("{}", usage());
                        return ExitCode::from(2);
                    }
                }
            }
            "-h" | "--help" => {
                println!("{}", usage());
                return ExitCode::SUCCESS;
            }
            other if other.starts_with("--registry=") => {
                registry_path = other["--registry=".len()..].to_string();
            }
            other if other.starts_with("--root=") => {
                root = other["--root=".len()..].to_string();
            }
            other => {
                eprintln!("obligations: unknown argument {other:?}");
                eprintln!("{}", usage());
                return ExitCode::from(2);
            }
        }
        position += 1;
    }

    let registry = match Registry::load(Path::new(&registry_path)) {
        Ok(registry) => registry,
        Err(reason) => {
            eprintln!("REGISTRY_INVALID {reason}");
            return ExitCode::FAILURE;
        }
    };

    if verify {
        return print_verify(&verify_evidence(&registry, Path::new(&root)));
    }

    let summary = registry.summary();
    if as_json {
        println!("{}", encode(&summary_json(&summary)));
    } else {
        print_human(registry.len(), &summary);
    }
    ExitCode::SUCCESS
}

fn print_verify(report: &VerifyReport) -> ExitCode {
    for check in &report.checks {
        let status = match check.status {
            EvidenceStatus::Ok => "OK",
            EvidenceStatus::Unbound => "UNBOUND",
            EvidenceStatus::Missing => "MISSING",
            EvidenceStatus::DigestMismatch { .. } => "MISMATCH",
        };
        println!("EVIDENCE {} {status} {}", check.id, check.path);
    }

    if report.ok {
        println!("VERIFY_OK");
        ExitCode::SUCCESS
    } else {
        eprintln!("VERIFY_STALE {}", report.stale_ids.len());
        ExitCode::FAILURE
    }
}

fn print_human(len: usize, summary: &Summary) {
    println!("REGISTRY_OK obligations={len}");
    for state in STATES {
        let count = summary.counts.get(*state).copied().unwrap_or(0);
        println!("STATE {state} {count}");
    }
    println!("ACTIONABLE {}", summary.actionable.len());
    for id in &summary.actionable {
        println!("  {id}");
    }
    println!("BLOCKED_BY {}", summary.blocked_by.len());
    for (id, blockers) in &summary.blocked_by {
        if blockers.is_empty() {
            println!("  {id} <-");
        } else {
            println!("  {id} <- {}", blockers.join(","));
        }
    }
    println!("SATISFIED {}", summary.satisfied.len());
    for record in &summary.satisfied {
        println!("  {} evidence={}", record.id, record.has_evidence);
    }
}

fn summary_json(summary: &Summary) -> Json {
    let counts = Json::Obj(
        summary
            .counts
            .iter()
            .map(|(state, count)| (state.clone(), Json::Num(*count as f64)))
            .collect(),
    );
    let actionable = Json::Arr(summary.actionable.iter().cloned().map(Json::Str).collect());
    let blocked_by = Json::Obj(
        summary
            .blocked_by
            .iter()
            .map(|(id, blockers)| {
                (
                    id.clone(),
                    Json::Arr(blockers.iter().cloned().map(Json::Str).collect()),
                )
            })
            .collect(),
    );
    let satisfied = Json::Arr(
        summary
            .satisfied
            .iter()
            .map(|record| {
                let mut members = BTreeMap::new();
                members.insert("id".to_string(), Json::Str(record.id.clone()));
                members.insert("has_evidence".to_string(), Json::Bool(record.has_evidence));
                Json::Obj(members)
            })
            .collect(),
    );

    let mut root = BTreeMap::new();
    root.insert("counts".to_string(), counts);
    root.insert("actionable".to_string(), actionable);
    root.insert("blocked_by".to_string(), blocked_by);
    root.insert("satisfied".to_string(), satisfied);
    Json::Obj(root)
}

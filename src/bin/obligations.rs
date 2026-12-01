//! `obligations` — validate and summarise the evidence-driven obligation ledger.
//!
//! usage: `obligations [--registry <path>] [--json] [--verify [--root <dir>]]
//!        [--dashboard [--blockers <path>]]`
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
//!
//! With `--dashboard`, the command derives `STATE`, `ACTIONABLE`, `CRITICAL` and
//! `BLOCKERS` lines from the registry and `research/blockers.json` (override with
//! `--blockers <path>`). An absent blockers file is treated as empty and noted as
//! `BLOCKERS_ABSENT`. `--json` emits the dashboard as canonical JSON.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use tekmerion::obligations::{
    assurance_gate, verify_evidence, Blockers, Dashboard, EvidenceStatus, Registry, Summary,
    VerifyReport, BLOCKER_STATUSES, STATES,
};
use tekmerion::tools::json::{encode, Json};

const DEFAULT_REGISTRY: &str = "research/obligations.json";
const DEFAULT_BLOCKERS: &str = "research/blockers.json";
const DEFAULT_DISPOSITIONS: &str = "research/dispositions.json";

fn usage() -> &'static str {
    "usage: obligations [--registry <path>] [--json] [--verify [--root <dir>]] [--dashboard [--blockers <path>]] [--check [--blockers <path>] [--dispositions <path>] [--root <dir>]]"
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut registry_path = DEFAULT_REGISTRY.to_string();
    let mut as_json = false;
    let mut verify = false;
    let mut dashboard = false;
    let mut check = false;
    let mut root = ".".to_string();
    let mut blockers_path = DEFAULT_BLOCKERS.to_string();
    let mut dispositions_path = DEFAULT_DISPOSITIONS.to_string();

    let mut position = 0;
    while position < arguments.len() {
        let argument = arguments[position].as_str();
        match argument {
            "--json" => as_json = true,
            "--verify" => verify = true,
            "--dashboard" => dashboard = true,
            "--check" => check = true,
            "--blockers" => {
                position += 1;
                match arguments.get(position) {
                    Some(path) => blockers_path = path.clone(),
                    None => {
                        eprintln!("{}", usage());
                        return ExitCode::from(2);
                    }
                }
            }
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
            "--dispositions" => {
                position += 1;
                match arguments.get(position) {
                    Some(path) => dispositions_path = path.clone(),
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
            other if other.starts_with("--blockers=") => {
                blockers_path = other["--blockers=".len()..].to_string();
            }
            other if other.starts_with("--root=") => {
                root = other["--root=".len()..].to_string();
            }
            other if other.starts_with("--dispositions=") => {
                dispositions_path = other["--dispositions=".len()..].to_string();
            }
            other => {
                eprintln!("obligations: unknown argument {other:?}");
                eprintln!("{}", usage());
                return ExitCode::from(2);
            }
        }
        position += 1;
    }

    if check {
        return run_check(
            Path::new(&registry_path),
            Path::new(&blockers_path),
            Path::new(&root),
            Path::new(&dispositions_path),
        );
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

    if dashboard {
        return print_dashboard(&registry, Path::new(&blockers_path), as_json);
    }

    let summary = registry.summary();
    if as_json {
        println!("{}", encode(&summary_json(&summary)));
    } else {
        print_human(registry.len(), &summary);
    }
    ExitCode::SUCCESS
}

fn run_check(
    registry_path: &Path,
    blockers_path: &Path,
    root: &Path,
    dispositions_path: &Path,
) -> ExitCode {
    let registry = match Registry::load(registry_path) {
        Ok(registry) => registry,
        Err(reason) => {
            eprintln!("CHECK_FAIL registry: {reason}");
            return ExitCode::FAILURE;
        }
    };

    let blockers = if blockers_path.exists() {
        let blockers = match Blockers::load(blockers_path) {
            Ok(blockers) => blockers,
            Err(reason) => {
                eprintln!("CHECK_FAIL blockers: {reason}");
                return ExitCode::FAILURE;
            }
        };
        if let Err(reason) = blockers.validate(&registry) {
            eprintln!("CHECK_FAIL blockers: {reason}");
            return ExitCode::FAILURE;
        }
        blockers
    } else {
        eprintln!("BLOCKERS_ABSENT");
        Blockers { list: Vec::new() }
    };

    let dispositions = std::fs::read(dispositions_path).ok();

    let report = assurance_gate(&registry, &blockers, root, dispositions.as_deref());
    if report.ok {
        println!("CHECK_OK");
        ExitCode::SUCCESS
    } else {
        for violation in &report.violations {
            eprintln!("CHECK_FAIL {violation}");
        }
        ExitCode::FAILURE
    }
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

fn print_dashboard(registry: &Registry, blockers_path: &Path, as_json: bool) -> ExitCode {
    let (blockers, absent) = if blockers_path.exists() {
        match Blockers::load(blockers_path) {
            Ok(blockers) => (blockers, false),
            Err(reason) => {
                eprintln!("BLOCKERS_INVALID {reason}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        (Blockers { list: Vec::new() }, true)
    };

    if let Err(reason) = blockers.validate(registry) {
        eprintln!("BLOCKERS_INVALID {reason}");
        return ExitCode::FAILURE;
    }

    let dashboard = registry.dashboard(&blockers);

    if as_json {
        if absent {
            eprintln!("BLOCKERS_ABSENT");
        }
        println!("{}", encode(&dashboard_json(&dashboard)));
        return ExitCode::SUCCESS;
    }

    if absent {
        println!("BLOCKERS_ABSENT");
    }
    println!("DASHBOARD");
    for state in STATES {
        let count = dashboard.counts.get(*state).copied().unwrap_or(0);
        println!("STATE {state} {count}");
    }
    println!("ACTIONABLE {}", dashboard.actionable.len());
    for critical in &dashboard.critical {
        println!("CRITICAL {} {}", critical.id, critical.dependents);
    }
    for status in BLOCKER_STATUSES {
        let count = dashboard.blockers.get(*status).copied().unwrap_or(0);
        println!("BLOCKERS {status} {count}");
    }
    ExitCode::SUCCESS
}

fn dashboard_json(dashboard: &Dashboard) -> Json {
    let counts = Json::Obj(
        dashboard
            .counts
            .iter()
            .map(|(state, count)| (state.clone(), Json::Num(*count as f64)))
            .collect(),
    );
    let actionable = Json::Arr(
        dashboard
            .actionable
            .iter()
            .cloned()
            .map(Json::Str)
            .collect(),
    );
    let critical = Json::Arr(
        dashboard
            .critical
            .iter()
            .map(|entry| {
                let mut members = BTreeMap::new();
                members.insert("id".to_string(), Json::Str(entry.id.clone()));
                members.insert("dependents".to_string(), Json::Num(entry.dependents as f64));
                Json::Obj(members)
            })
            .collect(),
    );
    let blockers = Json::Obj(
        dashboard
            .blockers
            .iter()
            .map(|(status, count)| (status.clone(), Json::Num(*count as f64)))
            .collect(),
    );

    let mut root = BTreeMap::new();
    root.insert("counts".to_string(), counts);
    root.insert("actionable".to_string(), actionable);
    root.insert("critical".to_string(), critical);
    root.insert("blockers".to_string(), blockers);
    Json::Obj(root)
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

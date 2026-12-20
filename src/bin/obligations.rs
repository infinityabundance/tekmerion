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

//! With `--import-inventory <path>` combined with `--out <path>`, the command
//! folds the historical TODO inventory's backlog items (PARTIAL, BLOCKED and
//! contradicting TICKED boxes) into the canonical registry as explicit
//! `AWAITING_REVIEW` obligations. A duplicate id is refused (`IMPORT_FAIL`); a
//! repeated import adds nothing. Success prints `IMPORT_OK added=<n> total=<m>`.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use tekmerion::obligations::{
    assurance_gate, import_inventory, run_acceptance, strict_gate_inputs, verify_evidence,
    write_acceptance_receipt, Blockers, Dashboard, EvidenceStatus, Registry, Summary, VerifyReport,
    BLOCKER_STATUSES, STATES,
};
use tekmerion::tools::json::{encode, Json};

const DEFAULT_REGISTRY: &str = "research/obligations.json";
const DEFAULT_BLOCKERS: &str = "research/blockers.json";
const DEFAULT_DISPOSITIONS: &str = "research/dispositions.json";

fn usage() -> &'static str {
    "usage: obligations [--registry <path>] [--json] [--verify [--root <dir>]] [--dashboard [--blockers <path>]] [--check [--strict] [--blockers <path>] [--dispositions <path>] [--root <dir>]] [--import-inventory <path> [--out <path>]] [--accept <id> [--accept-timeout <secs>] [--receipt-out <path>] [--revision <str>]]"
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut registry_path = DEFAULT_REGISTRY.to_string();
    let mut as_json = false;
    let mut verify = false;
    let mut dashboard = false;
    let mut check = false;
    let mut strict = false;
    let mut root = ".".to_string();
    let mut blockers_path = DEFAULT_BLOCKERS.to_string();
    let mut dispositions_path = DEFAULT_DISPOSITIONS.to_string();
    let mut import_inventory_path: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut accept_id: Option<String> = None;
    let mut accept_timeout: u64 = 300;
    let mut receipt_out: Option<String> = None;
    // The revision that an acceptance receipt records. It is supplied explicitly
    // via `--revision` (default "unversioned"); it is intentionally NOT read from
    // a TEKMERION_* env var, so the recorded revision is always an explicit,
    // immutable choice rather than ambient state. (This also keeps the binary's
    // env surface matching the declared set in src/tools/config.rs.)
    let mut revision = "unversioned".to_string();

    let mut position = 0;
    while position < arguments.len() {
        let argument = arguments[position].as_str();
        match argument {
            "--json" => as_json = true,
            "--verify" => verify = true,
            "--dashboard" => dashboard = true,
            "--check" => check = true,
            "--strict" => strict = true,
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
            "--import-inventory" => {
                position += 1;
                match arguments.get(position) {
                    Some(path) => import_inventory_path = Some(path.clone()),
                    None => {
                        eprintln!("{}", usage());
                        return ExitCode::from(2);
                    }
                }
            }
            "--out" => {
                position += 1;
                match arguments.get(position) {
                    Some(path) => out_path = Some(path.clone()),
                    None => {
                        eprintln!("{}", usage());
                        return ExitCode::from(2);
                    }
                }
            }
            "--accept" => {
                position += 1;
                match arguments.get(position) {
                    Some(id) => accept_id = Some(id.clone()),
                    None => {
                        eprintln!("{}", usage());
                        return ExitCode::from(2);
                    }
                }
            }
            "--accept-timeout" => {
                position += 1;
                match arguments
                    .get(position)
                    .and_then(|value| value.parse::<u64>().ok())
                {
                    Some(secs) => accept_timeout = secs,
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
            "--receipt-out" => {
                position += 1;
                match arguments.get(position) {
                    Some(path) => receipt_out = Some(path.clone()),
                    None => {
                        eprintln!("{}", usage());
                        return ExitCode::from(2);
                    }
                }
            }
            "--revision" => {
                position += 1;
                match arguments.get(position) {
                    Some(value) => revision = value.clone(),
                    None => {
                        eprintln!("{}", usage());
                        return ExitCode::from(2);
                    }
                }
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
            other if other.starts_with("--import-inventory=") => {
                import_inventory_path = Some(other["--import-inventory=".len()..].to_string());
            }
            other if other.starts_with("--out=") => {
                out_path = Some(other["--out=".len()..].to_string());
            }
            other if other.starts_with("--accept=") => {
                accept_id = Some(other["--accept=".len()..].to_string());
            }
            other if other.starts_with("--accept-timeout=") => {
                match other["--accept-timeout=".len()..].parse::<u64>() {
                    Ok(secs) => accept_timeout = secs,
                    Err(_) => {
                        eprintln!("{}", usage());
                        return ExitCode::from(2);
                    }
                }
            }
            other if other.starts_with("--receipt-out=") => {
                receipt_out = Some(other["--receipt-out=".len()..].to_string());
            }
            other if other.starts_with("--revision=") => {
                revision = other["--revision=".len()..].to_string();
            }
            other => {
                eprintln!("obligations: unknown argument {other:?}");
                eprintln!("{}", usage());
                return ExitCode::from(2);
            }
        }
        position += 1;
    }

    if let Some(inventory_path) = import_inventory_path.as_deref() {
        let destination = out_path.clone().unwrap_or_else(|| registry_path.clone());
        return run_import(
            Path::new(&registry_path),
            Path::new(inventory_path),
            Path::new(&destination),
        );
    }

    if check {
        return run_check(
            Path::new(&registry_path),
            Path::new(&blockers_path),
            Path::new(&root),
            Path::new(&dispositions_path),
            strict,
        );
    }

    let registry = match Registry::load(Path::new(&registry_path)) {
        Ok(registry) => registry,
        Err(reason) => {
            eprintln!("REGISTRY_INVALID {reason}");
            return ExitCode::FAILURE;
        }
    };

    if let Some(id) = accept_id.as_deref() {
        return run_acceptance_cli(
            &registry,
            id,
            accept_timeout,
            receipt_out.as_deref().map(Path::new),
            &revision,
        );
    }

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
    strict: bool,
) -> ExitCode {
    let registry = match Registry::load(registry_path) {
        Ok(registry) => registry,
        Err(reason) => {
            eprintln!("CHECK_FAIL registry: {reason}");
            return ExitCode::FAILURE;
        }
    };

    let loaded_blockers = if blockers_path.exists() {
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
        Some(blockers)
    } else {
        // A missing blockers file is tolerated by a lenient check and noted.
        // A strict check reports it below instead of treating it as empty.
        if !strict {
            eprintln!("BLOCKERS_ABSENT");
        }
        None
    };

    let dispositions = std::fs::read(dispositions_path).ok();

    // Strict mode fails closed: an absent or unreadable secondary input is a
    // violation, never silently an empty one.
    if strict {
        let missing = strict_gate_inputs(loaded_blockers.as_ref(), dispositions.as_deref());
        if !missing.is_empty() {
            for violation in &missing {
                let path = if violation.ends_with(" blockers") {
                    blockers_path
                } else {
                    dispositions_path
                };
                eprintln!("CHECK_FAIL {violation}: {}", path.display());
            }
            return ExitCode::FAILURE;
        }
    }

    let blockers = loaded_blockers.unwrap_or(Blockers { list: Vec::new() });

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

fn run_acceptance_cli(
    registry: &Registry,
    id: &str,
    timeout_secs: u64,
    receipt_out: Option<&Path>,
    revision: &str,
) -> ExitCode {
    let obligation = match registry.get(id) {
        Some(obligation) => obligation,
        None => {
            eprintln!("ACCEPT_UNKNOWN {id}");
            return ExitCode::from(2);
        }
    };

    println!("ACCEPT_RUN {id} :: {}", obligation.verification_command);
    match run_acceptance(obligation, timeout_secs) {
        Ok(report) => {
            let success = report.ok && !report.timed_out;
            if report.timed_out {
                eprintln!("ACCEPT_TIMEOUT {id}");
            } else if report.ok {
                println!("ACCEPT_OK {id} rc=0 sha256={}", report.output_sha256);
            } else {
                let rc = report.exit_code.unwrap_or(-1);
                eprintln!("ACCEPT_FAIL {id} rc={rc} sha256={}", report.output_sha256);
            }

            if let Some(path) = receipt_out {
                match write_acceptance_receipt(path, &report, revision) {
                    Ok(digest) => {
                        let line = format!("ACCEPT_RECEIPT {} sha256={digest}", path.display());
                        if success {
                            println!("{line}");
                        } else {
                            eprintln!("{line}");
                        }
                    }
                    Err(reason) => eprintln!("ACCEPT_RECEIPT_ERROR {reason}"),
                }
            }

            if success {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(reason) => {
            eprintln!("ACCEPT_ERROR {reason}");
            ExitCode::FAILURE
        }
    }
}

fn run_import(registry_path: &Path, inventory_path: &Path, out_path: &Path) -> ExitCode {
    let registry = match Registry::load(registry_path) {
        Ok(registry) => registry,
        Err(reason) => {
            eprintln!("IMPORT_FAIL registry: {reason}");
            return ExitCode::FAILURE;
        }
    };

    let inventory = match std::fs::read(inventory_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!(
                "IMPORT_FAIL cannot read {}: {error}",
                inventory_path.display()
            );
            return ExitCode::FAILURE;
        }
    };

    let report = match import_inventory(&registry, &inventory) {
        Ok(report) => report,
        Err(reason) => {
            eprintln!("IMPORT_FAIL {reason}");
            return ExitCode::FAILURE;
        }
    };

    let rendered = render_registry(&report.registry);
    if let Some(parent) = out_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(error) = write_atomic(out_path, rendered.as_bytes()) {
        eprintln!("IMPORT_FAIL cannot write {}: {error}", out_path.display());
        return ExitCode::FAILURE;
    }

    println!(
        "IMPORT_OK added={} updated={} total={}",
        report.added,
        report.updated,
        report.registry.len()
    );
    ExitCode::SUCCESS
}

/// Transactionally replace `path` with `bytes`: write a sibling temp file, then
/// `rename` it into place. A crash mid-write leaves the temp file, never a
/// truncated canonical ledger (TELOS.040 atomic replacement).
fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    let tmp = match dir {
        Some(dir) => dir.join(format!(
            ".{}.tmp.{}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("ledger"),
            std::process::id()
        )),
        None => std::path::PathBuf::from(format!(
            ".{}.tmp.{}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("ledger"),
            std::process::id()
        )),
    };
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Render the registry as stable, human-readable JSON.
fn render_registry(registry: &Registry) -> String {
    let mut out = String::new();
    render_json(&registry.to_json(), 0, &mut out);
    out.push('\n');
    out
}

fn render_json(value: &Json, level: usize, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Json::Num(number) => out.push_str(&number.to_string()),
        Json::Int(number) => out.push_str(&number.to_string()),
        Json::UInt(number) => out.push_str(&number.to_string()),
        Json::Str(text) => out.push_str(&encode(&Json::Str(text.clone()))),
        Json::Arr(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (index, item) in items.iter().enumerate() {
                indent(level + 1, out);
                render_json(item, level + 1, out);
                if index + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            indent(level, out);
            out.push(']');
        }
        Json::Obj(members) => {
            if members.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (index, (key, item)) in members.iter().enumerate() {
                indent(level + 1, out);
                out.push_str(&encode(&Json::Str(key.clone())));
                out.push_str(": ");
                render_json(item, level + 1, out);
                if index + 1 < members.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            indent(level, out);
            out.push('}');
        }
    }
}

fn indent(level: usize, out: &mut String) {
    for _ in 0..level {
        out.push_str("  ");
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

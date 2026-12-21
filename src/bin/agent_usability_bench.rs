//! `agent_usability_bench` — offline, bounded fresh-agent usability benchmark
//! with eight real-CLI scenarios (T11.134.12).
//!
//! usage:
//!   agent_usability_bench [--repo <dir>] [--bin <tekmerion>]
//!                         [--timeout-ms <n>]
//!                         [--measurements-dir <dir>]
//!                         [--measurements-json <path>]
//!                         [--measurements-md <path>]
//!
//! All work uses isolated temporary HOME/state/working directories with an
//! empty PATH. No network, no Python, no repository mutation.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use tekmerion::tools::agent_usability::{
    measure, render_markdown, UsabilityOptions, USABILITY_SCHEMA,
};
use tekmerion::tools::json::{self, Json};

fn ensure_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
    }
    Ok(())
}

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    ensure_parent(path)?;
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn resolve_binary(repo: &Path, explicit: Option<PathBuf>) -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    if let Some(path) = explicit {
        candidates.push(path);
    }
    if let Ok(value) = std::env::var("TEKMERION_BIN") {
        if !value.trim().is_empty() {
            candidates.push(PathBuf::from(value));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("tekmerion"));
        }
    }
    candidates.push(repo.join("target/debug/tekmerion"));
    candidates.push(repo.join("target/release/tekmerion"));
    for candidate in &candidates {
        if candidate.is_file() {
            return Ok(candidate.clone());
        }
    }
    Err(format!(
        "could not locate tekmerion binary; tried {:?}",
        candidates
    ))
}

fn usage() {
    eprintln!(
        "usage: agent_usability_bench [--repo <dir>] [--bin <tekmerion>]\n\
         \x20                           [--timeout-ms <n>]\n\
         \x20                           [--measurements-dir <dir>]\n\
         \x20                           [--measurements-json <path>]\n\
         \x20                           [--measurements-md <path>]\n\
         \nOffline and bounded; writes only to the given output paths and isolated temporary directories."
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut repo = PathBuf::from(".");
    let mut explicit_bin: Option<PathBuf> = None;
    let mut timeout_ms: Option<u64> = None;
    let mut measurements_dir: Option<PathBuf> = None;
    let mut measurements_json: Option<PathBuf> = None;
    let mut measurements_md: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        let next = |index: usize| -> Result<String, String> {
            args.get(index + 1)
                .cloned()
                .ok_or_else(|| format!("option {arg} requires a value"))
        };
        match arg {
            "-h" | "--help" => {
                usage();
                return ExitCode::SUCCESS;
            }
            "--repo" => match next(index) {
                Ok(value) => {
                    repo = PathBuf::from(value);
                    index += 2;
                }
                Err(error) => {
                    eprintln!("agent_usability_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--bin" => match next(index) {
                Ok(value) => {
                    explicit_bin = Some(PathBuf::from(value));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("agent_usability_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--timeout-ms" => match next(index).and_then(|value| {
                value
                    .parse::<u64>()
                    .map_err(|_| "invalid --timeout-ms".to_string())
            }) {
                Ok(value) => {
                    timeout_ms = Some(value.max(1000));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("agent_usability_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--measurements-dir" => match next(index) {
                Ok(value) => {
                    measurements_dir = Some(PathBuf::from(value));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("agent_usability_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--measurements-json" => match next(index) {
                Ok(value) => {
                    measurements_json = Some(PathBuf::from(value));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("agent_usability_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--measurements-md" => match next(index) {
                Ok(value) => {
                    measurements_md = Some(PathBuf::from(value));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("agent_usability_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("agent_usability_bench: unknown argument {other}");
                usage();
                return ExitCode::from(2);
            }
        }
    }
    let repo = match fs::canonicalize(&repo) {
        Ok(path) => path,
        Err(error) => {
            eprintln!(
                "agent_usability_bench: cannot resolve repo {}: {error}",
                repo.display()
            );
            return ExitCode::FAILURE;
        }
    };
    let bin = match resolve_binary(&repo, explicit_bin) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("agent_usability_bench: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut options = UsabilityOptions::new(&repo, &bin);
    if let Some(value) = timeout_ms {
        options.command_timeout_ms = value;
    }
    let doc = match measure(&options) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("agent_usability_bench: measurement failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(dir) = &measurements_dir {
        let dir = if dir.is_absolute() {
            dir.clone()
        } else {
            repo.join(dir)
        };
        if measurements_json.is_none() {
            measurements_json = Some(dir.join("agent-usability.json"));
        }
        if measurements_md.is_none() {
            measurements_md = Some(dir.join("agent-usability.md"));
        }
    }
    let resolve_output = |path: PathBuf| -> PathBuf {
        if path.is_absolute() {
            path
        } else {
            repo.join(path)
        }
    };
    let mut wrote_any = false;
    if let Some(path) = measurements_json {
        let path = resolve_output(path);
        if let Err(error) = write_file(&path, &format!("{}\n", json::encode_pretty(&doc, 2))) {
            eprintln!("agent_usability_bench: {error}");
            return ExitCode::FAILURE;
        }
        eprintln!("wrote {}", path.display());
        wrote_any = true;
    }
    if let Some(path) = measurements_md {
        let path = resolve_output(path);
        if let Err(error) = write_file(&path, &render_markdown(&doc)) {
            eprintln!("agent_usability_bench: {error}");
            return ExitCode::FAILURE;
        }
        eprintln!("wrote {}", path.display());
        wrote_any = true;
    }
    if !wrote_any {
        println!("{}", json::encode(&doc));
    } else {
        let totals = doc.get("totals").cloned().unwrap_or(Json::Null);
        println!(
            "{}",
            json::encode(&Json::object([
                ("schema", Json::Str(USABILITY_SCHEMA.to_string()),),
                (
                    "scenarios_passed",
                    totals
                        .get("scenarios_passed")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                (
                    "scenarios_total",
                    totals.get("scenarios_total").cloned().unwrap_or(Json::Null),
                ),
                (
                    "all_passed",
                    totals.get("all_passed").cloned().unwrap_or(Json::Null),
                ),
                ("totals", totals,),
            ]))
        );
    }
    ExitCode::SUCCESS
}

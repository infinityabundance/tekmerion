//! `cli_quality_bench` — offline, bounded frontier CLI quality benchmark and
//! scorecard generator (T11.133.10).
//!
//! usage:
//!   cli_quality_bench [--repo <dir>] [--bin <tekmerion>] [--fast]
//!                     [--iterations <n>] [--startup-iterations <n>]
//!                     [--feedback-iterations <n>] [--eta-runs <n>]
//!                     [--measurements-dir <dir>]
//!                     [--measurements-json <path>] [--measurements-md <path>]
//!                     [--scorecard-json <path>] [--scorecard-md <path>]
//!
//! All work uses temporary state directories. No network, no Python, no
//! repository mutation.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use tekmerion::tools::cli_quality::{
    measure, render_measurements_markdown, render_scorecard_markdown, scorecard, QualityOptions,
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
        "usage: cli_quality_bench [--repo <dir>] [--bin <tekmerion>] [--fast]\n\
         \x20                     [--iterations <n>] [--startup-iterations <n>]\n\
         \x20                     [--feedback-iterations <n>] [--eta-runs <n>]\n\
         \x20                     [--measurements-dir <dir>]\n\
         \x20                     [--measurements-json <path>] [--measurements-md <path>]\n\
         \x20                     [--scorecard-json <path>] [--scorecard-md <path>]\n\
         \nOffline and bounded; writes only to the given output paths and temporary state dirs."
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut repo = PathBuf::from(".");
    let mut explicit_bin: Option<PathBuf> = None;
    let mut fast = false;
    let mut iterations: Option<u32> = None;
    let mut startup_iterations: Option<u32> = None;
    let mut feedback_iterations: Option<u32> = None;
    let mut eta_runs: Option<u32> = None;
    let mut measurements_dir: Option<PathBuf> = None;
    let mut measurements_json: Option<PathBuf> = None;
    let mut measurements_md: Option<PathBuf> = None;
    let mut scorecard_json: Option<PathBuf> = None;
    let mut scorecard_md: Option<PathBuf> = None;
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
            "--fast" => {
                fast = true;
                index += 1;
            }
            "--repo" => match next(index) {
                Ok(value) => {
                    repo = PathBuf::from(value);
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--bin" => match next(index) {
                Ok(value) => {
                    explicit_bin = Some(PathBuf::from(value));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--iterations" => match next(index).and_then(|v| {
                v.parse::<u32>()
                    .map_err(|_| "invalid --iterations".to_string())
            }) {
                Ok(value) => {
                    iterations = Some(value);
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--startup-iterations" => match next(index).and_then(|v| {
                v.parse::<u32>()
                    .map_err(|_| "invalid --startup-iterations".to_string())
            }) {
                Ok(value) => {
                    startup_iterations = Some(value);
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--feedback-iterations" => match next(index).and_then(|v| {
                v.parse::<u32>()
                    .map_err(|_| "invalid --feedback-iterations".to_string())
            }) {
                Ok(value) => {
                    feedback_iterations = Some(value);
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--eta-runs" => match next(index).and_then(|v| {
                v.parse::<u32>()
                    .map_err(|_| "invalid --eta-runs".to_string())
            }) {
                Ok(value) => {
                    eta_runs = Some(value);
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--measurements-dir" => match next(index) {
                Ok(value) => {
                    measurements_dir = Some(PathBuf::from(value));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--measurements-json" => match next(index) {
                Ok(value) => {
                    measurements_json = Some(PathBuf::from(value));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--measurements-md" => match next(index) {
                Ok(value) => {
                    measurements_md = Some(PathBuf::from(value));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--scorecard-json" => match next(index) {
                Ok(value) => {
                    scorecard_json = Some(PathBuf::from(value));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            "--scorecard-md" => match next(index) {
                Ok(value) => {
                    scorecard_md = Some(PathBuf::from(value));
                    index += 2;
                }
                Err(error) => {
                    eprintln!("cli_quality_bench: {error}");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("cli_quality_bench: unknown argument {other}");
                usage();
                return ExitCode::from(2);
            }
        }
    }
    let repo = match fs::canonicalize(&repo) {
        Ok(path) => path,
        Err(error) => {
            eprintln!(
                "cli_quality_bench: cannot resolve repo {}: {error}",
                repo.display()
            );
            return ExitCode::FAILURE;
        }
    };
    let bin = match resolve_binary(&repo, explicit_bin) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("cli_quality_bench: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut options = if fast {
        QualityOptions::fast(&repo, &bin)
    } else {
        QualityOptions::new(&repo, &bin)
    };
    if let Some(value) = iterations {
        options.overhead_iterations = value.max(1);
    }
    if let Some(value) = startup_iterations {
        options.startup_iterations = value.max(1);
    }
    if let Some(value) = feedback_iterations {
        options.feedback_iterations = value.max(1);
    }
    if let Some(value) = eta_runs {
        options.eta_runs = value.max(2);
    }
    let measurement_doc = match measure(&options) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("cli_quality_bench: measurement failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let scorecard_doc = scorecard(&measurement_doc);
    if let Some(dir) = &measurements_dir {
        let dir = if dir.is_absolute() {
            dir.clone()
        } else {
            repo.join(dir)
        };
        if measurements_json.is_none() {
            measurements_json = Some(dir.join("cli-quality.json"));
        }
        if measurements_md.is_none() {
            measurements_md = Some(dir.join("cli-quality.md"));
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
        if let Err(error) = write_file(
            &path,
            &format!("{}\n", json::encode_pretty(&measurement_doc, 2)),
        ) {
            eprintln!("cli_quality_bench: {error}");
            return ExitCode::FAILURE;
        }
        eprintln!("wrote {}", path.display());
        wrote_any = true;
    }
    if let Some(path) = measurements_md {
        let path = resolve_output(path);
        if let Err(error) = write_file(&path, &render_measurements_markdown(&measurement_doc)) {
            eprintln!("cli_quality_bench: {error}");
            return ExitCode::FAILURE;
        }
        eprintln!("wrote {}", path.display());
        wrote_any = true;
    }
    if let Some(path) = scorecard_json {
        let path = resolve_output(path);
        if let Err(error) = write_file(
            &path,
            &format!("{}\n", json::encode_pretty(&scorecard_doc, 2)),
        ) {
            eprintln!("cli_quality_bench: {error}");
            return ExitCode::FAILURE;
        }
        eprintln!("wrote {}", path.display());
        wrote_any = true;
    }
    if let Some(path) = scorecard_md {
        let path = resolve_output(path);
        if let Err(error) = write_file(&path, &render_scorecard_markdown(&scorecard_doc)) {
            eprintln!("cli_quality_bench: {error}");
            return ExitCode::FAILURE;
        }
        eprintln!("wrote {}", path.display());
        wrote_any = true;
    }
    if !wrote_any {
        println!("{}", json::encode(&measurement_doc));
    } else {
        println!(
            "{}",
            json::encode(&Json::object([
                (
                    "measurement_schema",
                    Json::Str(tekmerion::tools::cli_quality::QUALITY_SCHEMA.to_string()),
                ),
                (
                    "scorecard_schema",
                    Json::Str(tekmerion::tools::cli_quality::SCORECARD_SCHEMA.to_string()),
                ),
                (
                    "overall_score",
                    scorecard_doc
                        .get("overall_score")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                (
                    "interpretation",
                    scorecard_doc
                        .get("interpretation")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
            ]))
        );
    }
    ExitCode::SUCCESS
}

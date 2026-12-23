//! `width_parametric` native measurement CLI (T11.118.13).
//!
//! **Not on the verdict path.** Prints the deterministic operation-count and
//! measured wall-time report for the width-parametric construction over the
//! committed development width family.

use std::path::PathBuf;
use std::process::ExitCode;

use tekmerion::tools::json;
use tekmerion::tools::width_parametric;

fn root_dir() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn parse_widths(text: &str) -> Result<Vec<usize>, String> {
    let mut widths = Vec::new();
    for part in text.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let width = trimmed
            .parse::<usize>()
            .map_err(|error| format!("invalid width `{trimmed}`: {error}"))?;
        widths.push(width);
    }
    if widths.is_empty() {
        return Err("width list is empty".to_string());
    }
    Ok(widths)
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut widths: Vec<usize> = width_parametric::SCALING_WIDTHS.to_vec();
    let mut block_size = width_parametric::DEFAULT_BLOCK_SIZE;
    let mut iterations = 20usize;
    let mut ops_only = false;
    let mut discovery_only = false;
    let mut out: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "-h" | "--help" => {
                println!(
                    "usage: width_parametric [--widths 4,5,...] [--block-size N] [--iterations N] [--ops-only] [--discovery] [--out FILE]"
                );
                return ExitCode::SUCCESS;
            }
            "--ops-only" => {
                ops_only = true;
                i += 1;
            }
            "--discovery" => {
                discovery_only = true;
                i += 1;
            }
            "--widths" | "--block-size" | "--iterations" | "--out" => {
                if i + 1 >= argv.len() {
                    eprintln!("width_parametric: argument {arg}: expected one argument");
                    return ExitCode::from(2);
                }
                let value = argv[i + 1].clone();
                i += 2;
                match arg {
                    "--widths" => match parse_widths(&value) {
                        Ok(parsed) => widths = parsed,
                        Err(error) => {
                            eprintln!("width_parametric: {error}");
                            return ExitCode::from(2);
                        }
                    },
                    "--block-size" => match value.parse::<usize>() {
                        Ok(parsed) if parsed > 0 => block_size = parsed,
                        _ => {
                            eprintln!("width_parametric: invalid block size `{value}`");
                            return ExitCode::from(2);
                        }
                    },
                    "--iterations" => match value.parse::<usize>() {
                        Ok(parsed) if parsed > 0 => iterations = parsed,
                        _ => {
                            eprintln!("width_parametric: invalid iterations `{value}`");
                            return ExitCode::from(2);
                        }
                    },
                    "--out" => out = Some(PathBuf::from(value)),
                    _ => unreachable!(),
                }
            }
            other => {
                eprintln!("width_parametric: unrecognized argument `{other}`");
                return ExitCode::from(2);
            }
        }
    }
    if discovery_only {
        match width_parametric::discovery_experiment_json() {
            Ok(report) => {
                let text = format!("{}\n", json::encode_pretty(&report, 2));
                if let Some(path) = out {
                    if let Err(error) = std::fs::write(&path, text.as_bytes()) {
                        eprintln!("width_parametric: cannot write {}: {error}", path.display());
                        return ExitCode::from(1);
                    }
                }
                print!("{text}");
                return ExitCode::SUCCESS;
            }
            Err(error) => {
                eprintln!("width_parametric: {error}");
                return ExitCode::from(1);
            }
        }
    }
    let report = if ops_only {
        match width_parametric::build_operation_report(&widths, block_size) {
            Ok(report) => report,
            Err(error) => {
                eprintln!("width_parametric: {error}");
                return ExitCode::from(1);
            }
        }
    } else {
        match width_parametric::build_measured_report(&root_dir(), &widths, block_size, iterations)
        {
            Ok(report) => report,
            Err(error) => {
                eprintln!("width_parametric: {error}");
                return ExitCode::from(1);
            }
        }
    };
    let text = format!("{}\n", json::encode_pretty(&report, 2));
    if let Some(path) = out {
        if let Err(error) = std::fs::write(&path, text.as_bytes()) {
            eprintln!("width_parametric: cannot write {}: {error}", path.display());
            return ExitCode::from(1);
        }
    }
    print!("{text}");
    ExitCode::SUCCESS
}

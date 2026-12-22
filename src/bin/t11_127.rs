//! `t11_127` native CLI for T11.127.2/.3/.4/.5/.6 tools. **Not on the verdict
//! path.**
//!
//! Subcommands:
//!   proof-tree-metrics [--root DIR] [--json|--markdown]
//!   construction-boundary [--json|--check] [--file PATH]
//!   theory-exploration [--json]
//!   instruction-corpus [--json]
//!   progress-search [--json]

use std::path::PathBuf;
use std::process::ExitCode;

use tekmerion::tools::construction_boundary;
use tekmerion::tools::instruction_corpus;
use tekmerion::tools::json;
use tekmerion::tools::progress_search;
use tekmerion::tools::proof_tree_metrics;
use tekmerion::tools::theory_exploration;

fn usage() -> &'static str {
    "usage: t11_127 <subcommand> [options]\n\
     subcommands:\n\
       proof-tree-metrics [--root DIR] [--json|--markdown]\n\
       construction-boundary [--json|--check] [--file PATH]\n\
       theory-exploration [--json]\n\
       instruction-corpus [--json]\n\
       progress-search [--json]\n\
     Not on the verdict path."
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    };
    let rest = &args[1..];
    match command.as_str() {
        "proof-tree-metrics" => proof_tree_metrics_cli(rest),
        "construction-boundary" => construction_boundary_cli(rest),
        "theory-exploration" => theory_exploration_cli(rest),
        "instruction-corpus" => instruction_corpus_cli(rest),
        "progress-search" => progress_search_cli(rest),
        "--help" | "-h" => {
            println!("{}", usage());
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("t11_127: unknown subcommand {other:?}\n{}", usage());
            ExitCode::from(2)
        }
    }
}

fn proof_tree_metrics_cli(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut markdown = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("t11_127 proof-tree-metrics: --root needs a directory");
                    return ExitCode::from(2);
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--json" => {
                markdown = false;
                index += 1;
            }
            "--markdown" => {
                markdown = true;
                index += 1;
            }
            other => {
                eprintln!("t11_127 proof-tree-metrics: unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    match proof_tree_metrics::build_report(&root) {
        Ok(report) => {
            if markdown {
                print!("{}", proof_tree_metrics::render_markdown(&report));
            } else {
                println!("{}", json::encode(&report));
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_127 proof-tree-metrics: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}

fn construction_boundary_cli(args: &[String]) -> ExitCode {
    let mut file: Option<PathBuf> = None;
    let mut check = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--file" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("t11_127 construction-boundary: --file needs a path");
                    return ExitCode::from(2);
                };
                file = Some(PathBuf::from(value));
                index += 2;
            }
            "--json" => {
                check = false;
                index += 1;
            }
            "--check" => {
                check = true;
                index += 1;
            }
            other => {
                eprintln!("t11_127 construction-boundary: unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    if let Some(path) = file {
        return match construction_boundary::validate_declaration_file(&path) {
            Ok(summary) => {
                println!("{}", construction_boundary::summary_line(&summary));
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("t11_127 construction-boundary: REFUSED {error}");
                ExitCode::from(1)
            }
        };
    }
    let doc = construction_boundary::default_declaration();
    match construction_boundary::validate_declaration(&doc) {
        Ok(summary) => {
            if check {
                println!("{}", construction_boundary::summary_line(&summary));
            } else {
                println!("{}", json::encode(&doc));
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_127 construction-boundary: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}

fn theory_exploration_cli(args: &[String]) -> ExitCode {
    if args.iter().any(|arg| arg != "--json") {
        eprintln!("t11_127 theory-exploration: unknown argument");
        return ExitCode::from(2);
    }
    match theory_exploration::build_report() {
        Ok(report) => {
            println!("{}", json::encode(&report));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_127 theory-exploration: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}

fn instruction_corpus_cli(args: &[String]) -> ExitCode {
    if args.iter().any(|arg| arg != "--json") {
        eprintln!("t11_127 instruction-corpus: unknown argument");
        return ExitCode::from(2);
    }
    match instruction_corpus::build_report() {
        Ok(report) => {
            println!("{}", json::encode(&report));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_127 instruction-corpus: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}

fn progress_search_cli(args: &[String]) -> ExitCode {
    if args.iter().any(|arg| arg != "--json") {
        eprintln!("t11_127 progress-search: unknown argument");
        return ExitCode::from(2);
    }
    match progress_search::build_report() {
        Ok(report) => {
            println!("{}", json::encode(&report));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_127 progress-search: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}

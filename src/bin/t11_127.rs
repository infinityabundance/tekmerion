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

use tekmerion::tools::amplification_metrics;
use tekmerion::tools::conditional_select;
use tekmerion::tools::constraint_propagation;
use tekmerion::tools::construction_boundary;
use tekmerion::tools::instruction_corpus;
use tekmerion::tools::json;
use tekmerion::tools::memory_efficiency;
use tekmerion::tools::obstruction_domains;
use tekmerion::tools::progress_search;
use tekmerion::tools::proof_tree_metrics;
use tekmerion::tools::theory_exploration;

fn usage() -> &'static str {
    "usage: t11_127 <subcommand> [options]\n\
     subcommands:\n\
       proof-tree-metrics [--root DIR] [--json|--markdown]\n\
       construction-boundary [--root DIR] [--json|--check] [--file PATH]\n\
       theory-exploration [--json]\n\
       instruction-corpus [--json]\n\
       progress-search [--json]\n\
       conditional-select [--root DIR] [--json]\n\
       obstruction-domains [--root DIR] [--json]\n\
       constraint-propagation [--json]\n\
       liveness-invariant [--json]\n\
       amplification-metrics [--root DIR] [--json]\n\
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
        "conditional-select" => conditional_select_cli(rest),
        "obstruction-domains" => obstruction_domains_cli(rest),
        "constraint-propagation" => constraint_propagation_cli(rest),
        "liveness-invariant" => liveness_invariant_cli(rest),
        "amplification-metrics" => amplification_metrics_cli(rest),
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
    let mut root = PathBuf::from(".");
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
            "--root" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("t11_127 construction-boundary: --root needs a directory");
                    return ExitCode::from(2);
                };
                root = PathBuf::from(value);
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
        let doc = match std::fs::read(&path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| json::parse(&bytes).map_err(|error| format!("invalid JSON: {error}")))
        {
            Ok(doc) => doc,
            Err(error) => {
                eprintln!("t11_127 construction-boundary: REFUSED {error}");
                return ExitCode::from(1);
            }
        };
        let summary = match construction_boundary::validate_declaration(&doc) {
            Ok(summary) => summary,
            Err(error) => {
                eprintln!("t11_127 construction-boundary: REFUSED {error}");
                return ExitCode::from(1);
            }
        };
        if let Err(error) = construction_boundary::validate_bridge_resolution(&root, &doc) {
            eprintln!("t11_127 construction-boundary: REFUSED {error}");
            return ExitCode::from(1);
        }
        println!("{}", construction_boundary::summary_line(&summary));
        return ExitCode::SUCCESS;
    }
    let doc = construction_boundary::default_declaration();
    let summary = match construction_boundary::validate_declaration(&doc) {
        Ok(summary) => summary,
        Err(error) => {
            eprintln!("t11_127 construction-boundary: REFUSED {error}");
            return ExitCode::from(1);
        }
    };
    if let Err(error) = construction_boundary::validate_bridge_resolution(&root, &doc) {
        eprintln!("t11_127 construction-boundary: REFUSED {error}");
        return ExitCode::from(1);
    }
    if check {
        println!("{}", construction_boundary::summary_line(&summary));
    } else {
        println!("{}", json::encode(&doc));
    }
    ExitCode::SUCCESS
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

fn parse_root_only(args: &[String], command: &str) -> Result<PathBuf, ExitCode> {
    let mut root = PathBuf::from(".");
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("t11_127 {command}: --root needs a directory");
                    return Err(ExitCode::from(2));
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--json" => index += 1,
            other => {
                eprintln!("t11_127 {command}: unknown argument {other}");
                return Err(ExitCode::from(2));
            }
        }
    }
    Ok(root)
}

fn conditional_select_cli(args: &[String]) -> ExitCode {
    let root = match parse_root_only(args, "conditional-select") {
        Ok(root) => root,
        Err(code) => return code,
    };
    match conditional_select::build_report(&root) {
        Ok(report) => {
            println!("{}", json::encode(&report));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_127 conditional-select: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}

fn obstruction_domains_cli(args: &[String]) -> ExitCode {
    let root = match parse_root_only(args, "obstruction-domains") {
        Ok(root) => root,
        Err(code) => return code,
    };
    match obstruction_domains::build_report(&root) {
        Ok(report) => {
            println!("{}", json::encode(&report));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_127 obstruction-domains: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}

fn constraint_propagation_cli(args: &[String]) -> ExitCode {
    if args.iter().any(|arg| arg != "--json") {
        eprintln!("t11_127 constraint-propagation: unknown argument");
        return ExitCode::from(2);
    }
    match constraint_propagation::build_report() {
        Ok(report) => {
            println!("{}", json::encode(&report));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_127 constraint-propagation: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}

fn liveness_invariant_cli(args: &[String]) -> ExitCode {
    if args.iter().any(|arg| arg != "--json") {
        eprintln!("t11_127 liveness-invariant: unknown argument");
        return ExitCode::from(2);
    }
    match memory_efficiency::liveness::build_liveness_invariant_report() {
        Ok(report) => {
            println!("{}", json::encode(&report));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_127 liveness-invariant: REFUSED {}", error.message);
            ExitCode::from(1)
        }
    }
}

fn amplification_metrics_cli(args: &[String]) -> ExitCode {
    let root = match parse_root_only(args, "amplification-metrics") {
        Ok(root) => root,
        Err(code) => return code,
    };
    match amplification_metrics::build_report(&root) {
        Ok(report) => {
            println!("{}", json::encode(&report));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_127 amplification-metrics: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}

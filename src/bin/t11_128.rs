//! `t11_128` native CLI for T11.128.1/.2/.3/.4/.5/.6/.7/.8 tools. **Not on
//! the verdict path.**
//!
//! Subcommands:
//!   assurance-algebra [--json]
//!   doctrine-laws [--root DIR] [--json|--check|--write-baseline PATH]
//!   assurance-gate [--json]
//!   assurance-continuity [--json]
//!   evidence-projections [--json]
//!   in-toto-predicates [--json]
//!   assurance-stack [--json]
//!   checker-refinement [--json]

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use tekmerion::tools::assurance_algebra;
use tekmerion::tools::assurance_continuity;
use tekmerion::tools::assurance_gate;
use tekmerion::tools::assurance_stack;
use tekmerion::tools::checker_refinement;
use tekmerion::tools::doctrine_laws;
use tekmerion::tools::evidence_projection;
use tekmerion::tools::in_toto_predicates;
use tekmerion::tools::json;

fn usage() -> &'static str {
    "usage: t11_128 <subcommand> [options]\n\
     subcommands:\n\
       assurance-algebra [--json]\n\
       doctrine-laws [--root DIR] [--json|--check|--write-baseline PATH]\n\
       assurance-gate [--json]\n\
       assurance-continuity [--json]\n\
       evidence-projections [--json]\n\
       in-toto-predicates [--json]\n\
       assurance-stack [--json]\n\
       checker-refinement [--json]\n\
     Not on the verdict path."
}

fn parse_root_only(args: &[String], name: &str) -> Result<PathBuf, ExitCode> {
    let mut root = PathBuf::from(".");
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("t11_128 {name}: --root needs a directory");
                    return Err(ExitCode::from(2));
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--json" => {
                index += 1;
            }
            other => {
                eprintln!("t11_128 {name}: unknown argument {other}");
                return Err(ExitCode::from(2));
            }
        }
    }
    Ok(root)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    };
    let rest = &args[1..];
    match command.as_str() {
        "assurance-algebra" => {
            if let Err(code) = parse_root_only(rest, "assurance-algebra") {
                return code;
            }
            match assurance_algebra::build_report() {
                Ok(report) => {
                    println!("{}", json::encode(&report));
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("t11_128 assurance-algebra: REFUSED {error}");
                    ExitCode::from(1)
                }
            }
        }
        "doctrine-laws" => doctrine_laws_cli(rest),
        "assurance-gate" => {
            if let Err(code) = parse_root_only(rest, "assurance-gate") {
                return code;
            }
            match assurance_gate::build_report() {
                Ok(report) => {
                    println!("{}", json::encode(&report));
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("t11_128 assurance-gate: REFUSED {error}");
                    ExitCode::from(1)
                }
            }
        }
        "assurance-continuity" => {
            if let Err(code) = parse_root_only(rest, "assurance-continuity") {
                return code;
            }
            match assurance_continuity::build_report() {
                Ok(report) => {
                    println!("{}", json::encode(&report));
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("t11_128 assurance-continuity: REFUSED {error}");
                    ExitCode::from(1)
                }
            }
        }
        "--help" | "-h" => {
            println!("{}", usage());
            ExitCode::SUCCESS
        }
        "evidence-projections" => run_json_subcommand(
            rest,
            "evidence-projections",
            evidence_projection::build_report,
        ),
        "in-toto-predicates" => {
            run_json_subcommand(rest, "in-toto-predicates", in_toto_predicates::build_report)
        }
        "assurance-stack" => {
            run_json_subcommand(rest, "assurance-stack", assurance_stack::build_report)
        }
        "checker-refinement" => {
            run_json_subcommand(rest, "checker-refinement", checker_refinement::build_report)
        }
        other => {
            eprintln!("t11_128: unknown subcommand {other:?}\n{}", usage());
            ExitCode::from(2)
        }
    }
}

fn run_json_subcommand<E: std::fmt::Display>(
    args: &[String],
    name: &str,
    build: fn() -> Result<json::Json, E>,
) -> ExitCode {
    if let Err(code) = parse_root_only(args, name) {
        return code;
    }
    match build() {
        Ok(report) => {
            println!("{}", json::encode(&report));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("t11_128 {name}: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}

fn doctrine_laws_cli(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut check_mode = false;
    let mut write_baseline: Option<PathBuf> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("t11_128 doctrine-laws: --root needs a directory");
                    return ExitCode::from(2);
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--json" => {
                check_mode = false;
                index += 1;
            }
            "--check" => {
                check_mode = true;
                index += 1;
            }
            "--write-baseline" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("t11_128 doctrine-laws: --write-baseline needs a path");
                    return ExitCode::from(2);
                };
                write_baseline = Some(PathBuf::from(value));
                index += 2;
            }
            other => {
                eprintln!("t11_128 doctrine-laws: unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    if let Some(path) = write_baseline {
        return match doctrine_laws::build_baseline_document(&root) {
            Ok(doc) => {
                if let Some(parent) = path.parent() {
                    if let Err(error) = fs::create_dir_all(parent) {
                        eprintln!(
                            "t11_128 doctrine-laws: cannot create {}: {error}",
                            parent.display()
                        );
                        return ExitCode::from(1);
                    }
                }
                let encoded = format!("{}\n", json::encode(&doc));
                if let Err(error) = fs::write(&path, encoded) {
                    eprintln!(
                        "t11_128 doctrine-laws: cannot write {}: {error}",
                        path.display()
                    );
                    return ExitCode::from(1);
                }
                let count = doc.get_u64("item_count").unwrap_or(0);
                println!(
                    "doctrine_laws: wrote baseline {} (item_count={count})",
                    path.display()
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("t11_128 doctrine-laws: REFUSED {error}");
                ExitCode::from(1)
            }
        };
    }
    if check_mode {
        let summary = doctrine_laws::check(&root);
        println!("{}", doctrine_laws::summary_line(&summary));
        for problem in &summary.problems {
            eprintln!("  - {problem}");
        }
        if summary.ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        }
    } else {
        match doctrine_laws::build_report(&root) {
            Ok(report) => {
                println!("{}", json::encode(&report));
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("t11_128 doctrine-laws: REFUSED {error}");
                ExitCode::from(1)
            }
        }
    }
}

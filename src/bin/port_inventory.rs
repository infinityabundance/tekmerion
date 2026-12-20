//! `port_inventory` — Python-to-Rust porting inventory and fail-closed tracker.
//!
//! usage: `port_inventory [--root <dir>] [--write | --check] [--json]`
//!
//! * `--write` regenerates `research/rust-port-inventory.json` and `.md`.
//! * `--check` (default when no mode is given unless `--json`) validates that
//!   every `.py` file is classified, overrides are valid, and the ledger is
//!   current. It exits non-zero on any failure.
//! * `--json` prints the generated JSON to stdout without writing (refuses on
//!   an unclassified or invalid override, like `--write`).
//!
//! All output is deterministic; no Python is executed.

use std::path::PathBuf;
use std::process::ExitCode;

use tekmerion::tools::json;
use tekmerion::tools::port_inventory::{
    analyze, check_inventory, load_overrides, write_inventory, InventoryProblem,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Check,
    Write,
    Json,
}

fn usage() {
    eprintln!(
        "usage: port_inventory [--root <dir>] [--write | --check] [--json]\n\
         --write  regenerate research/rust-port-inventory.{{json,md}}\n\
         --check  fail closed on unclassified/stale/invalid (default)\n\
         --json   print the canonical pretty JSON ledger to stdout"
    );
}

fn report_problems(problems: &[InventoryProblem]) {
    for problem in problems {
        eprintln!("PORT_INVENTORY_ERROR {}", problem.render());
    }
}

fn main() -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut mode: Option<Mode> = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--root" => match arguments.next() {
                Some(value) => root = PathBuf::from(value),
                None => {
                    eprintln!("port_inventory: --root needs a directory");
                    return ExitCode::from(2);
                }
            },
            "--write" => {
                if mode == Some(Mode::Check) || mode == Some(Mode::Json) {
                    eprintln!("port_inventory: choose one of --write, --check, --json");
                    return ExitCode::from(2);
                }
                mode = Some(Mode::Write);
            }
            "--check" => {
                if mode == Some(Mode::Write) || mode == Some(Mode::Json) {
                    eprintln!("port_inventory: choose one of --write, --check, --json");
                    return ExitCode::from(2);
                }
                mode = Some(Mode::Check);
            }
            "--json" => {
                if mode == Some(Mode::Write) || mode == Some(Mode::Check) {
                    eprintln!("port_inventory: choose one of --write, --check, --json");
                    return ExitCode::from(2);
                }
                mode = Some(Mode::Json);
            }
            "-h" | "--help" => {
                usage();
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("port_inventory: unknown argument {other}");
                usage();
                return ExitCode::from(2);
            }
        }
    }
    let mode = mode.unwrap_or(Mode::Check);
    if !root.is_dir() {
        eprintln!(
            "PORT_INVENTORY_ERROR root-not-directory: {}",
            root.display()
        );
        return ExitCode::FAILURE;
    }
    match mode {
        Mode::Write => match write_inventory(&root) {
            Ok(outcome) => {
                println!(
                    "PORT_INVENTORY_WRITE_OK files={} bytes={} lines={} json_bytes={} markdown_bytes={}",
                    outcome.total_files,
                    outcome.total_bytes,
                    outcome.total_lines,
                    outcome.json_bytes,
                    outcome.markdown_bytes
                );
                println!(
                    "wrote {} and {}",
                    root.join("research/rust-port-inventory.json").display(),
                    root.join("research/rust-port-inventory.md").display()
                );
                ExitCode::SUCCESS
            }
            Err(problems) => {
                report_problems(&problems);
                ExitCode::FAILURE
            }
        },
        Mode::Check => {
            let result = check_inventory(&root);
            if result.ok {
                println!("{}", result.summary());
                ExitCode::SUCCESS
            } else {
                report_problems(&result.problems);
                eprintln!("{}", result.summary());
                ExitCode::FAILURE
            }
        }
        Mode::Json => match load_overrides(&root) {
            Err(problems) => {
                report_problems(&problems);
                ExitCode::FAILURE
            }
            Ok(overrides) => match analyze(&root, &overrides) {
                Ok(inventory) => {
                    // Validate the JSON encoder round-trip before printing.
                    let rendered = inventory.render_json();
                    if let Err(error) = json::parse(rendered.as_bytes()) {
                        eprintln!("PORT_INVENTORY_ERROR json-roundtrip: {error}");
                        return ExitCode::FAILURE;
                    }
                    print!("{rendered}");
                    ExitCode::SUCCESS
                }
                Err(problems) => {
                    report_problems(&problems);
                    ExitCode::FAILURE
                }
            },
        },
    }
}

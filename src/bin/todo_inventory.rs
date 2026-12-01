//! `todo_inventory` — inventory every checklist box in a log.
//!
//! Unlike `todo_triage`, which only reads `- [ ]`, this tool recognises the
//! ticked (`[x]`/`[X]`), partial (`[~]`) and blocked (`[!]`) markers too, and it
//! records indented and nested items. Its dispositions are candidate states: a
//! tick is `TICKED_UNVERIFIED`, never `SATISFIED`.
//!
//! usage: `todo_inventory [--input <path>] [--out <path>] [--json]`
//!
//! * `--input` defaults to `TODO.md`.
//! * `--out` writes the canonical JSON to that path.
//! * `--json` without `--out` prints the JSON to stdout.
//!
//! A one-line summary is always printed: to stderr when `--json` is set (so
//! stdout is pure JSON), otherwise to stdout.

use std::path::PathBuf;
use std::process::ExitCode;

use tekmerion::tools::json::encode;
use tekmerion::tools::todo_inventory::{inventory, to_json, Inventory};

fn summary_line(inventory: &Inventory) -> String {
    let count = |kind: &str| *inventory.counts.get(kind).unwrap_or(&0);
    format!(
        "INVENTORY total={} OPEN={} TICKED={} PARTIAL={} BLOCKED={} contradictions={}",
        inventory.total,
        count("OPEN"),
        count("TICKED"),
        count("PARTIAL"),
        count("BLOCKED"),
        inventory.contradictions
    )
}

fn usage() {
    eprintln!("usage: todo_inventory [--input <path>] [--out <path>] [--json]");
    eprintln!("reads TODO.md by default");
}

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let mut input = PathBuf::from("TODO.md");
    let mut out: Option<PathBuf> = None;
    let mut json = false;

    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--input" => match arguments.next() {
                Some(value) => input = PathBuf::from(value),
                None => {
                    eprintln!("todo_inventory: --input needs a path");
                    return ExitCode::from(2);
                }
            },
            "--out" => match arguments.next() {
                Some(value) => out = Some(PathBuf::from(value)),
                None => {
                    eprintln!("todo_inventory: --out needs a path");
                    return ExitCode::from(2);
                }
            },
            "--json" => json = true,
            "-h" | "--help" => {
                usage();
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("todo_inventory: unknown argument {other}");
                usage();
                return ExitCode::from(2);
            }
        }
    }

    let text = match std::fs::read_to_string(&input) {
        Ok(text) => text,
        Err(error) => {
            eprintln!(
                "TODO_INVENTORY_FAIL cannot read {}: {error}",
                input.display()
            );
            return ExitCode::FAILURE;
        }
    };

    let inventory = inventory(&text);
    let summary = summary_line(&inventory);
    if json {
        eprintln!("{summary}");
    } else {
        println!("{summary}");
    }

    let rendered = encode(&to_json(&inventory));
    match &out {
        Some(path) => {
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(error) = std::fs::write(path, rendered.as_bytes()) {
                eprintln!(
                    "TODO_INVENTORY_FAIL cannot write {}: {error}",
                    path.display()
                );
                return ExitCode::FAILURE;
            }
        }
        None => {
            if json {
                println!("{rendered}");
            }
        }
    }

    ExitCode::SUCCESS
}

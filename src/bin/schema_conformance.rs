//! `schema_conformance` — permanent native checker for committed public schema
//! contracts (T11.134.9). **Not on the verdict path.**
//!
//! usage: `schema_conformance [--root <dir>] [--baseline <path>] [--write-baseline <path>] [--json]`

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_conformance;

fn usage() -> String {
    "usage: schema_conformance [--root <dir>] [--baseline <path>] [--write-baseline <path>] [--json]\n\
     --root <dir>              repository root containing schemas/ (default: current directory)\n\
     --baseline <path>         baseline manifest (default: tests/t11_134_8_support/schema_baseline.json under root)\n\
     --write-baseline <path>   write the current schema baseline manifest (explicit maintenance action)\n\
     --json                    emit the machine-readable conformance document\n"
        .to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut root = PathBuf::from(".");
    let mut baseline: Option<PathBuf> = None;
    let mut write_baseline: Option<PathBuf> = None;
    let mut json_output = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("schema_conformance: --root needs a directory");
                    std::process::exit(2);
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--baseline" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("schema_conformance: --baseline needs a path");
                    std::process::exit(2);
                };
                baseline = Some(PathBuf::from(value));
                index += 2;
            }
            "--write-baseline" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("schema_conformance: --write-baseline needs a path");
                    std::process::exit(2);
                };
                write_baseline = Some(PathBuf::from(value));
                index += 2;
            }
            "--json" => {
                json_output = true;
                index += 1;
            }
            "--help" | "-h" => {
                print!("{}", usage());
                std::process::exit(0);
            }
            other => {
                eprintln!("schema_conformance: unknown argument {other}\n{}", usage());
                std::process::exit(2);
            }
        }
    }
    if let Some(path) = write_baseline {
        match schema_conformance::build_baseline(&root) {
            Ok(doc) => {
                if let Some(parent) = path.parent() {
                    if let Err(error) = fs::create_dir_all(parent) {
                        eprintln!(
                            "schema_conformance: cannot create {}: {error}",
                            parent.display()
                        );
                        std::process::exit(1);
                    }
                }
                let encoded = format!("{}\n", json::encode(&doc));
                if let Err(error) = fs::write(&path, encoded) {
                    eprintln!(
                        "schema_conformance: cannot write {}: {error}",
                        path.display()
                    );
                    std::process::exit(1);
                }
                if json_output {
                    println!("{}", json::encode(&doc));
                } else {
                    println!(
                        "schema_conformance: wrote baseline {} ({} schema(s))",
                        path.display(),
                        doc.get("schema_count").and_then(Json::as_u64).unwrap_or(0)
                    );
                }
                std::process::exit(0);
            }
            Err(errors) => {
                eprintln!("schema_conformance: cannot build baseline:");
                for error in errors {
                    eprintln!("  - {error}");
                }
                std::process::exit(1);
            }
        }
    }
    let doc = schema_conformance::run_conformance(&root, baseline.as_deref());
    let ok = doc.get("ok").and_then(Json::as_bool).unwrap_or(false);
    if json_output {
        println!("{}", json::encode(&doc));
    } else if ok {
        println!(
            "schema_conformance: ok ({} schema(s), breaking=0, additive={})",
            doc.get("schema_count").and_then(Json::as_u64).unwrap_or(0),
            doc.get("additive_changes")
                .and_then(Json::as_u64)
                .unwrap_or(0)
        );
    } else {
        println!("schema_conformance: FAILED");
        if let Some(errors) = doc.get("errors").and_then(Json::as_array) {
            for error in errors {
                if let Some(text) = error.as_str() {
                    println!("  - {text}");
                }
            }
        }
    }
    std::process::exit(if ok { 0 } else { 1 });
}

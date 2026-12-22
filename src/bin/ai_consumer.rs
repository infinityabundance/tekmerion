//! `ai_consumer` — native CLI for T11.129 AI consumer capabilities.
//!
//! Subcommands: `reason`, `check`, `discover`, `generalize`, `retrieve`,
//! `inspect` (the six-operation contract) plus `benchmark` and `contract`.
//! Capability requests are JSON files or stdin; results are canonical JSON.
//! All operations are offline and read-only unless an explicit `--output`
//! path is provided.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use tekmerion::tools::ai_consumer::{self, contract, ConsumerError};
use tekmerion::tools::json::{self, Json};

const CAPABILITY_COMMANDS: [&str; 6] = [
    "reason",
    "check",
    "discover",
    "generalize",
    "retrieve",
    "inspect",
];

fn usage() -> String {
    "usage: ai_consumer <command> [options]\n\
     \n\
     Commands:\n\
     \x20 reason       counterfactual worlds, checkpoints, strongest, VOI, ambiguity\n\
     \x20 check        proof-carrying answers, derivations, reconciliation\n\
     \x20 discover     ambiguity/counterexample, strongest certified nearby results, VOI\n\
     \x20 generalize   context checkpoint compression, weaker/strongest conclusions\n\
     \x20 retrieve     permission-policy-gated context retrieval, known fact lookup\n\
     \x20 inspect      assurance manifests, checkpoints, reconciliation, contract\n\
     \x20 benchmark    run measured T11.129.9 latency/target benchmark\n\
     \x20 contract     print the six-operation integration contract\n\
     \n\
     Options:\n\
     \x20 --request <path>   JSON request file for capability commands (default: stdin)\n\
     \x20 --input <path>     alias for --request\n\
     \x20 --task <name>      capability task within the operation\n\
     \x20 --output <path>    explicitly write JSON result to this path as well as stdout\n\
     \x20 --compact          return the compact default response\n\
     \x20 --pretty           pretty-print JSON\n\
     \x20 -h, --help         show this help\n\
     \n\
     Exit codes: 0 ok/processed, 1 fail-closed refusal/invalid evidence, 2 usage or JSON/request error.\n"
        .to_string()
}

struct Options {
    command: String,
    request_path: Option<PathBuf>,
    task: Option<String>,
    output: Option<PathBuf>,
    compact: bool,
    pretty: bool,
}

fn parse_args(args: &[String]) -> Result<Option<Options>, String> {
    if args.is_empty() {
        return Err("missing command".to_string());
    }
    if args[0] == "-h" || args[0] == "--help" {
        return Ok(None);
    }
    let command = args[0].clone();
    let valid_command = CAPABILITY_COMMANDS.contains(&command.as_str())
        || command == "benchmark"
        || command == "contract";
    if !valid_command {
        return Err(format!("unknown command {command:?}"));
    }
    let mut request_path = None;
    let mut task = None;
    let mut output = None;
    let mut compact = false;
    let mut pretty = false;
    let mut index = 1usize;
    while index < args.len() {
        let arg = args[index].as_str();
        let next = |index: usize| -> Result<String, String> {
            args.get(index + 1)
                .cloned()
                .ok_or_else(|| format!("option {arg} requires a value"))
        };
        match arg {
            "--request" | "--input" => {
                request_path = Some(PathBuf::from(next(index)?));
                index += 2;
            }
            "--task" => {
                task = Some(next(index)?);
                index += 2;
            }
            "--output" => {
                output = Some(PathBuf::from(next(index)?));
                index += 2;
            }
            "--compact" => {
                compact = true;
                index += 1;
            }
            "--pretty" => {
                pretty = true;
                index += 1;
            }
            "-h" | "--help" => return Ok(None),
            other => return Err(format!("unknown option {other:?}")),
        }
    }
    if !CAPABILITY_COMMANDS.contains(&command.as_str())
        && (task.is_some() || request_path.is_some())
    {
        return Err(format!(
            "command {command:?} does not accept --task or --request"
        ));
    }
    Ok(Some(Options {
        command,
        request_path,
        task,
        output,
        compact,
        pretty,
    }))
}

fn read_request(options: &Options) -> Result<Json, String> {
    let text = if let Some(path) = &options.request_path {
        fs::read_to_string(path)
            .map_err(|error| format!("cannot read request {}: {error}", path.display()))?
    } else {
        let mut buffer = String::new();
        io::stdin()
            .read_to_string(&mut buffer)
            .map_err(|error| format!("cannot read request from stdin: {error}"))?;
        buffer
    };
    if text.trim().is_empty() {
        return Err("empty request JSON".to_string());
    }
    json::parse(text.as_bytes()).map_err(|error| format!("invalid request JSON: {error}"))
}

fn write_output(options: &Options, text: &str) -> Result<(), String> {
    if let Some(path) = &options.output {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|error| {
                    format!("cannot create directory {}: {error}", parent.display())
                })?;
            }
        }
        fs::write(path, format!("{text}\n"))
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    Ok(())
}

fn emit(options: &Options, value: &Json) -> Result<i32, String> {
    let text = if options.pretty {
        json::encode_pretty(value, 2)
    } else {
        json::encode(value)
    };
    write_output(options, &text)?;
    println!("{text}");
    let ok = value.get("ok").and_then(Json::as_bool).unwrap_or(true);
    Ok(if ok {
        ai_consumer::EXIT_OK
    } else {
        ai_consumer::EXIT_REFUSED
    })
}

fn run(options: Options) -> Result<i32, String> {
    let result: Result<Json, ConsumerError> = match options.command.as_str() {
        "benchmark" => contract::run_benchmark(),
        "contract" => contract::contract_document(),
        operation => {
            let request = read_request(&options)?;
            ai_consumer::dispatch(operation, options.task.as_deref(), &request)
        }
    };
    match result {
        Ok(value) => {
            let value = if options.compact {
                ai_consumer::compact_default_response(&value)
            } else {
                value
            };
            emit(&options, &value)
        }
        Err(error) => {
            eprintln!("ai_consumer: {}: {}", error.code, error.message);
            Ok(ai_consumer::EXIT_USAGE)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse_args(&args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            print!("{}", usage());
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("ai_consumer: {error}\n{}", usage());
            return ExitCode::from(ai_consumer::EXIT_USAGE as u8);
        }
    };
    match run(options) {
        Ok(code) => ExitCode::from(code as u8),
        Err(error) => {
            eprintln!("ai_consumer: {error}");
            ExitCode::from(ai_consumer::EXIT_USAGE as u8)
        }
    }
}

#[allow(dead_code)]
fn _unused_path(_: &Path) {}

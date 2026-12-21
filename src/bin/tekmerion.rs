//! `tekmerion` — native Rust CLI for verification, observability, coverage and
//! diagnostics (T11.130). No Python runtime, no network, read-only repository.
//!
//! Exit codes (stable):
//!   0 verified / ok
//!   1 disproved / not-established
//!   2 invalid-input
//!   3 not-found
//!   4 unknown operation/command
//!   5 unsupported / refused
//!   6 inconclusive
//!   7 interrupted
//!   8 resource-exhausted
//!  70 internal-error

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use tekmerion::tools::cli_config::{self, ColorChoice, LoadedConfig, ProfileSettings};
use tekmerion::tools::cli_discovery;
use tekmerion::tools::cli_support;
use tekmerion::tools::coverage::{self, CoverageFilters};
use tekmerion::tools::doctor;
use tekmerion::tools::execution_event::{now_unix_ms, validate_run_id, RunStore};
use tekmerion::tools::failure_explain;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::observability::{
    make_renderer_with_writers, ErrorClass, OutputFormat, RenderOptions, SafeRenderer,
    StructuredError,
};
use tekmerion::tools::proc;
use tekmerion::tools::sha256;
use tekmerion::tools::verify::{self, TargetKind, VerifyOptions, TOOL_VERSION};

#[derive(Default)]
struct GlobalArgs {
    repo: Option<String>,
    state_dir: Option<String>,
    config: Option<String>,
    profile: Option<String>,
    format: Option<String>,
    verbose: bool,
    quiet: bool,
    color: Option<String>,
    ascii: bool,
    reduced_motion: bool,
    help: bool,
    version: bool,
}

struct ResolvedCommon {
    config: LoadedConfig,
    profile_name: String,
    settings: ProfileSettings,
    format: OutputFormat,
    verbose: bool,
    quiet: bool,
    color: Option<bool>,
    ascii: bool,
    reduced_motion: bool,
    state_dir: PathBuf,
    repo_root: PathBuf,
}

fn main() {
    proc::install_signal_handlers();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let code = run(raw);
    std::process::exit(code);
}

fn scraped_format(args: &[String]) -> OutputFormat {
    for (index, arg) in args.iter().enumerate() {
        if arg == "--format" {
            if let Some(value) = args.get(index + 1) {
                if let Some(format) = OutputFormat::parse(value) {
                    return format;
                }
            }
        }
        if let Some(value) = arg.strip_prefix("--format=") {
            if let Some(format) = OutputFormat::parse(value) {
                return format;
            }
        }
    }
    OutputFormat::Human
}

fn emit_error(format: OutputFormat, error: &StructuredError) -> i32 {
    match format {
        OutputFormat::Human => {
            eprintln!("{}", error.render_human());
        }
        OutputFormat::Json | OutputFormat::Ndjson => {
            println!("{}", json::encode(&error.to_json()));
            eprintln!("{}", error.render_human());
        }
    }
    error.class.exit_code()
}

fn parse_globals(raw: &[String]) -> Result<(GlobalArgs, Vec<String>), StructuredError> {
    let mut global = GlobalArgs::default();
    let mut rest = Vec::new();
    let mut index = 0;
    let need = |raw: &[String], index: usize, flag: &str| -> Result<String, StructuredError> {
        raw.get(index).cloned().ok_or_else(|| {
            StructuredError::new(
                ErrorClass::InvalidInput,
                format!("option {flag} requires a value"),
            )
            .with_recovery(format!("see `tekmerion help` for {flag}"))
        })
    };
    while index < raw.len() {
        let arg = raw[index].as_str();
        match arg {
            "--repo" => {
                global.repo = Some(need(raw, index + 1, arg)?);
                index += 2;
            }
            "--state-dir" => {
                global.state_dir = Some(need(raw, index + 1, arg)?);
                index += 2;
            }
            "--config" => {
                global.config = Some(need(raw, index + 1, arg)?);
                index += 2;
            }
            "--profile" => {
                global.profile = Some(need(raw, index + 1, arg)?);
                index += 2;
            }
            "--format" => {
                global.format = Some(need(raw, index + 1, arg)?);
                index += 2;
            }
            "--color" => {
                global.color = Some(need(raw, index + 1, arg)?);
                index += 2;
            }
            "--no-color" => {
                global.color = Some("never".to_string());
                index += 1;
            }
            "-v" | "--verbose" => {
                global.verbose = true;
                index += 1;
            }
            "-q" | "--quiet" => {
                global.quiet = true;
                index += 1;
            }
            "--ascii" => {
                global.ascii = true;
                index += 1;
            }
            "--reduced-motion" => {
                global.reduced_motion = true;
                index += 1;
            }
            "-h" | "--help" => {
                global.help = true;
                index += 1;
            }
            "-V" | "--version" => {
                global.version = true;
                index += 1;
            }
            other => {
                rest.push(other.to_string());
                index += 1;
            }
        }
    }
    Ok((global, rest))
}

fn resolve_repo(global: &GlobalArgs) -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    match &global.repo {
        Some(value) => {
            let path = PathBuf::from(value);
            if path.is_absolute() {
                path
            } else {
                cwd.join(path)
            }
        }
        None => cwd,
    }
}

fn resolve_common(
    global: &GlobalArgs,
    require_config: bool,
) -> Result<ResolvedCommon, StructuredError> {
    let repo_root = resolve_repo(global);
    let config = match cli_config::load_config(&repo_root, global.config.as_deref()) {
        Ok(config) => config,
        Err(error) => {
            if require_config {
                return Err(StructuredError::new(ErrorClass::InvalidInput, error)
                    .with_recovery("fix .tekmerion/config.json or pass --config <path>; see `tekmerion config show`"));
            }
            LoadedConfig::empty()
        }
    };
    let (profile_name, settings) =
        match cli_config::select_profile(&config, global.profile.as_deref()) {
            Ok(found) => found,
            Err(error) => {
                if require_config || global.profile.is_some() {
                    return Err(StructuredError::new(ErrorClass::InvalidInput, error)
                        .with_recovery("use `tekmerion config show` to list declared profiles"));
                }
                ("default".to_string(), ProfileSettings::default())
            }
        };
    let format = match &global.format {
        Some(value) => OutputFormat::parse(value).ok_or_else(|| {
            StructuredError::new(
                ErrorClass::InvalidInput,
                format!("unknown format {value:?}; expected human|json|ndjson"),
            )
            .with_recovery("pass --format human|json|ndjson")
        })?,
        None => settings.format.unwrap_or(OutputFormat::Human),
    };
    let color_choice = match &global.color {
        Some(value) => Some(ColorChoice::parse(value).ok_or_else(|| {
            StructuredError::new(
                ErrorClass::InvalidInput,
                format!("unknown color mode {value:?}; expected auto|always|never"),
            )
            .with_recovery("pass --color auto|always|never or --no-color")
        })?),
        None => None,
    }
    .or(settings.color);
    let color_override = color_choice.and_then(ColorChoice::override_bool);
    let state_dir = if let Some(value) = &global.state_dir {
        PathBuf::from(value)
    } else if let Some(value) = &settings.state_dir {
        PathBuf::from(value)
    } else {
        RunStore::resolve(None)
    };
    Ok(ResolvedCommon {
        config,
        profile_name,
        format,
        verbose: global.verbose || settings.verbose.unwrap_or(false),
        quiet: global.quiet || settings.quiet.unwrap_or(false),
        color: color_override,
        ascii: global.ascii || settings.ascii.unwrap_or(false),
        reduced_motion: global.reduced_motion || settings.reduced_motion.unwrap_or(false),
        state_dir,
        repo_root,
        settings,
    })
}

fn run(raw: Vec<String>) -> i32 {
    let format_hint = scraped_format(&raw);
    let (global, rest) = match parse_globals(&raw) {
        Ok(parsed) => parsed,
        Err(error) => return emit_error(format_hint, &error),
    };
    if global.version && rest.is_empty() {
        println!("tekmerion {TOOL_VERSION} (native Rust CLI; no Python runtime)");
        return 0;
    }
    let Some(command) = rest.first().cloned() else {
        if global.help {
            if scraped_format(&raw) == OutputFormat::Json {
                match cli_discovery::help_json(None) {
                    Ok(doc) => {
                        println!("{}", json::encode(&doc));
                        return 0;
                    }
                    Err(error) => return emit_error(OutputFormat::Json, &error),
                }
            }
            print_help(None);
            return 0;
        }
        eprintln!("error: no command given\n");
        print_help(None);
        return ErrorClass::InvalidInput.exit_code();
    };
    let command_args: Vec<String> = rest.iter().skip(1).cloned().collect();
    if global.help || command == "help" {
        let mut json_flag = false;
        let mut topic: Option<String> = None;
        let mut tokens: Vec<String> = Vec::new();
        if command != "help" {
            tokens.push(command.clone());
        }
        tokens.extend(command_args.iter().cloned());
        for token in &tokens {
            if token == "--json" {
                json_flag = true;
                continue;
            }
            if token.starts_with('-') {
                continue;
            }
            if topic.is_none() {
                topic = Some(token.clone());
            }
        }
        let want_json = json_flag || scraped_format(&raw) == OutputFormat::Json;
        if want_json {
            match cli_discovery::help_json(topic.as_deref()) {
                Ok(doc) => {
                    println!("{}", json::encode(&doc));
                    return 0;
                }
                Err(error) => return emit_error(OutputFormat::Json, &error),
            }
        }
        print_help(topic.as_deref());
        return 0;
    }
    match command.as_str() {
        "verify" | "check" => cmd_verify(&global, &command_args),
        "runs" => cmd_runs(&global, &command_args),
        "explain" => cmd_explain(&global, &command_args),
        "inspect" => cmd_inspect(&global, &command_args),
        "status" => cmd_status(&global, &command_args),
        "capabilities" => cmd_capabilities(&global, &command_args),
        "coverage" => cmd_coverage(&global, &command_args),
        "doctor" => cmd_doctor(&global, &command_args),
        "completion" | "completions" => cmd_completion(&global, &command_args),
        "search" => cmd_search(&global, &command_args),
        "schema" => cmd_schema(&global, &command_args),
        "diff" => cmd_diff(&global, &command_args),
        "config" => cmd_config(&global, &command_args),
        "stats" => cmd_stats(&global, &command_args),
        "diagnostics" => cmd_diagnostics(&global, &command_args),
        "deps" => cmd_deps(&global, &command_args),
        "bench" => cmd_bench(&global, &command_args),
        "__complete" => cmd_complete_internal(&global, &command_args),
        other => {
            let candidates: Vec<&str> = cli_support::COMMANDS
                .iter()
                .map(|(name, _, _)| *name)
                .chain(std::iter::once("help"))
                .collect();
            let suggestion = suggest(other, &candidates);
            let mut error = StructuredError::new(
                ErrorClass::UnknownOperation,
                format!("unknown command {other:?}"),
            )
            .with_recovery("run `tekmerion help` for the command list");
            if let Some(suggestion) = suggestion {
                error = error.with_recovery(format!(
                    "did you mean `{suggestion}`? run `tekmerion help` for the command list"
                ));
            }
            emit_error(format_hint, &error)
        }
    }
}

// ---------------------------------------------------------------------------
// Help / suggestions
// ---------------------------------------------------------------------------

fn print_help(topic: Option<&str>) {
    if let Some(topic) = topic {
        match topic {
            "verify" => {
                println!("usage: tekmerion verify <target> [options]\n");
                println!("Verify a native certificate file, task id, claim JSON file, or evidence-bundle manifest.");
                println!("Targets are auto-detected; --kind overrides. Progress/events go to stderr (and the run journal);\nstdout carries the result (human report, one canonical JSON report, or NDJSON events + report).\n");
                println!("options:");
                for (_, _, args) in cli_support::COMMANDS
                    .iter()
                    .filter(|(name, _, _)| *name == "verify")
                {
                    for arg in *args {
                        println!("  {arg}");
                    }
                }
                println!("\nexamples:");
                println!("  tekmerion verify tests/fixtures/native/add_comm_8.cert");
                println!("  tekmerion verify tests/fixtures/native/sub_add_64.cert --format json");
                println!("  tekmerion verify arm.bignum_add.BIGNUM_ADD_CORRECT --format json");
                println!("  tekmerion verify research/assessments/claims/variant-a-generalises.claim.json --format json");
                println!(
                    "  tekmerion verify tests/fixtures/native/sub_add_64.cert --format ndjson"
                );
                println!("  tekmerion verify tests/fixtures/native/sub_add_64.cert --dry-run --format json");
                println!("  tekmerion verify tests/fixtures/native/sub_add_64.cert --timeout 5s --memory-limit 512M");
                println!("\n--timeout/--cpu-limit accept ms/s suffixes or seconds (e.g. 50ms, 5s, 5); --memory-limit accepts bytes or K/M/G suffixes.");
                println!("--memory-limit/--cpu-limit/--timeout use cooperative /proc monitoring (VmRSS, utime+stime) + stage-boundary checks; no RLIMIT_AS wrapper.");
                println!("exit codes: verified=0, refused-certificate=6 (inconclusive), unsupported=5, interrupted=7, resource-exhausted=8, invalid=2, not-found=3, internal=70");
            }
            "runs" => {
                println!("usage: tekmerion runs <list|inspect <run-id>|resume <run-id>|replay <run-id>|compare <a> <b>|stop <run-id>> [options]\n");
                println!("The run journal lives under the state dir (default .bench/tekmerion-runs, override with --state-dir or TEKMERION_STATE_DIR).");
                println!("  list [--format human|json|ndjson]");
                println!("  inspect <run-id> [--events] [--replay] [--html <path>]");
                println!("  resume <run-id>  (reuses the run only when spec/input digests match; otherwise restarts safely)");
                println!("  replay <run-id>  (deterministic reconstruction from recorded events)");
                println!("  compare <a> <b>  (compare two runs: verdict, reason, target, digests, event counts)");
                println!("  stop <run-id>    (SIGTERM to the recorded process group/pid for detached runs)");
                println!(
                    "run ids may be abbreviated to a unique prefix (e.g. `runs inspect run-123`)."
                );
            }
            "explain" => {
                println!(
                    "usage: tekmerion explain <obstruction-id> [--format human|json|ndjson]\n"
                );
                println!("Reads committed research/failures records natively (content-address checked), showing the record,");
                println!("related diagnoses/links/negative knowledge and explicit unavailable pieces. Prefix ids are accepted.");
                println!("example: tekmerion explain 0180002735f9 --format json");
            }
            "capabilities" => {
                println!("usage: tekmerion capabilities [--format json|human]\n");
                println!("Lists commands, flags, schemas, error classes, exit codes and trust boundary (native Rust; no Python).");
            }
            "coverage" => {
                println!("usage: tekmerion coverage [filters] [--format human|json|ndjson] [--watch] [--html <path>]\n");
                println!("Reads the real committed coverage ledger (279/898 official_accepted) and capability leverage/portfolio.");
                println!("filters: --arch --family --op --status --solver --provenance --construction --search");
                println!("options: --rows --no-leverage --deps <capability> --html <path> --watch --watch-interval-ms <ms> --watch-iterations <n>");
                println!("unavailable facets (explicitly refused if requested): --obstruction-class --method --cert-status");
                println!("examples:");
                println!("  tekmerion coverage --arch x86 --status official_accepted");
                println!("  tekmerion coverage --family p256 --format json --rows");
                println!("  tekmerion coverage --html .bench/coverage.html");
                println!("  tekmerion coverage --deps bound_derivation");
                println!("  tekmerion coverage --watch --watch-interval-ms 1000");
            }
            "doctor" => {
                println!("usage: tekmerion doctor [--format human|json] [--state-dir <dir>]\n");
                println!("Python-free checks: runtime, repo root, coverage/portfolio/frontier/failures/claims/fixtures data,");
                println!("authority binaries, schemas (+ live schema validation), config, state-dir writability, memory, env.");
                println!("exit codes: 0 all ok, 1 warnings, 2 failures.");
            }
            "completion" => {
                println!("usage: tekmerion completion <bash|zsh|fish>\n");
                println!("Prints a completion script for the tekmerion command surface.");
            }
            "config" => {
                println!("usage: tekmerion config show [--format human|json] [--config <path>] [--profile <name>]\n");
                println!("Project-local config path: .tekmerion/config.json (schema tekmerion.config/1); env TEKMERION_CONFIG / TEKMERION_PROFILE.");
                println!("Named profiles may set format, verbose, quiet, color, ascii, reduced_motion, state_dir, timeout_ms,");
                println!(
                    "memory_limit_bytes, stall_ms and notify. CLI flags override profile values."
                );
            }
            "stats" => {
                println!("usage: tekmerion stats [--format human|json] [--state-dir <dir>]\n");
                println!(
                    "Historical local run statistics and execution-profile calibration summary."
                );
            }
            "diagnostics" => {
                println!("usage: tekmerion diagnostics --search <text> [--limit <n>] [--format human|json]\n");
                println!(
                    "Searchable diagnostics over committed failure records and coverage rows."
                );
            }
            "deps" => {
                println!("usage: tekmerion deps <task-id|capability> [--format human|json]\n");
                println!("Proof/capability dependency exploration: task metadata/evidence/claims or capability prerequisite closure.");
            }
            "bench" => {
                println!("usage: tekmerion bench [--iterations <n>] [--fixture <path>] [--state-dir <dir>]\n");
                println!("Measures instrumentation overhead (event construction + NDJSON journal + /proc sampling) vs uninstrumented check.");
            }
            "check" => {
                println!("usage: tekmerion check <target> [options]\n");
                println!("Authoritative evidence/certificate/claim checking entry point; exact alias of `verify`.");
                println!("It dispatches to the same execution path and emits the same completion report/verdict/exit codes as verify.");
                println!("run `tekmerion help verify --json` for machine-readable arguments, options, exit codes and related commands.");
            }
            "inspect" => {
                println!("usage: tekmerion inspect [--kind auto|run|certificate|claim|evidence-bundle|task] <target> [options]\n");
                println!("Read-only inspection reusing existing native parsers:");
                println!(
                    "  run ids -> runs inspect journal/result document (tekmerion.run-inspect/1)"
                );
                println!("  certificate paths -> refcheck::diagnose stage/verdict report");
                println!("  claim paths -> claim::load_claim metadata (no role assessment)");
                println!("  evidence-bundle manifests -> manifest member presence/digest report");
                println!("  task ids -> committed coverage/failure/claim task summary");
                println!(
                    "options: --kind <...> --events --replay --format human|json|ndjson --json"
                );
                println!(
                    "unsupported target kinds are refused with error class unsupported (exit 5)."
                );
            }
            "status" => {
                println!("usage: tekmerion status [--format human|json] [--json] [--state-dir <dir>] [--repo <dir>]\n");
                println!("Read-only summary: doctor environment checks, local run state, verification verdict history and committed coverage status.");
                println!(
                    "Unreadable/unavailable fields are reported explicitly instead of fabricated."
                );
            }
            "search" => {
                println!(
                    "usage: tekmerion search <query> [--limit N] [--format human|json] [--json]\n"
                );
                println!("Deterministic search over committed task ids, capability names/aliases, mathematical families, architectures and");
                println!("semantic classifications from coverage.csv, coverage-lattice.csv, families.csv, coverage-frontier.json and committed vocabularies.");
                println!("Results are classified exact/related with counts; search never auto-resolves one ambiguous target.");
            }
            "schema" => {
                println!("usage: tekmerion schema [list] | <id-or-filename> | --schema <id-or-filename> [--format human|json] [--json]\n");
                println!("Lists committed schemas/*.json or shows one committed schema document. Reads only the committed schemas directory.");
                println!(
                    "Unknown schema ids/filenames fail closed with error class not-found (exit 3)."
                );
            }
            "diff" => {
                println!(
                    "usage: tekmerion diff <run-id-a> <run-id-b> [--format human|json] [--json]\n"
                );
                println!("Minimal real run-to-run comparison (exact alias of `runs compare`; schema tekmerion.run-compare/1).");
                println!(
                    "Certificate/artifact diff and impact analysis are deferred to T11.133.9."
                );
            }
            "completions" => {
                println!("usage: tekmerion completions <bash|zsh|fish>\n");
                println!("Alias of `completion`: prints a contextual completion script for the tekmerion command surface.");
            }
            other => {
                let suggestion = suggest(
                    other,
                    &cli_support::COMMANDS
                        .iter()
                        .map(|(n, _, _)| *n)
                        .collect::<Vec<_>>(),
                );
                eprintln!("error: no help topic {other:?}");
                if let Some(suggestion) = suggestion {
                    eprintln!("did you mean `tekmerion help {suggestion}`?");
                }
            }
        }
        return;
    }
    println!("tekmerion {TOOL_VERSION} — native Rust verification & observability CLI (no Python runtime)\n");
    println!("usage: tekmerion <command> [options]");
    println!();
    for (name, summary, _) in cli_support::COMMANDS {
        println!("  {name:<13} {summary}");
    }
    println!("  help          Show this help or help for a command (`tekmerion help verify`).");
    println!();
    println!("global options: --repo <dir> --state-dir <dir> --config <path> --profile <name> --format human|json|ndjson");
    println!("                --verbose/-v --quiet/-q --color auto|always|never --no-color --ascii --reduced-motion");
    println!("                --help/-h --version/-V");
    println!("environment:    NO_COLOR, CI, COLUMNS, TEKMERION_STATE_DIR, TEKMERION_CONFIG, TEKMERION_PROFILE, TEKMERION_ASCII,");
    println!("                TEKMERION_REDUCED_MOTION, TEKMERION_TEST_PHASE_DELAY_MS (test fault injection)");
    println!("exit codes:     0 verified/ok, 1 disproved, 2 invalid-input, 3 not-found, 4 unknown-operation,");
    println!("                5 unsupported/refused, 6 inconclusive, 7 interrupted, 8 resource-exhausted, 70 internal");
    println!("examples:");
    println!("  tekmerion verify tests/fixtures/native/add_comm_8.cert");
    println!("  tekmerion verify tests/fixtures/native/sub_add_64.cert --format ndjson");
    println!("  tekmerion coverage --arch x86 --status official_accepted");
    println!("  tekmerion doctor --format json");
    println!("  tekmerion explain 0180002735f9");
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
    let mut current = vec![0usize; b_chars.len() + 1];
    for (i, ca) in a_chars.iter().enumerate() {
        current[0] = i + 1;
        for (j, cb) in b_chars.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            current[j + 1] = (prev[j + 1] + 1).min(current[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut current);
    }
    prev[b_chars.len()]
}

fn suggest<'a>(input: &str, candidates: &[&'a str]) -> Option<&'a str> {
    let input_lower = input.to_ascii_lowercase();
    let mut scored: Vec<(usize, &'a str)> = candidates
        .iter()
        .map(|candidate| {
            (
                levenshtein(&input_lower, &candidate.to_ascii_lowercase()),
                *candidate,
            )
        })
        .filter(|(distance, _)| *distance <= 3 || *distance * 3 <= input_lower.len().max(3))
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    scored.first().map(|(_, candidate)| *candidate)
}

const GLOBAL_FLAGS: &[&str] = &[
    "--repo",
    "--state-dir",
    "--config",
    "--profile",
    "--format",
    "--color",
    "--no-color",
    "--verbose",
    "--quiet",
    "--ascii",
    "--reduced-motion",
    "--help",
    "--version",
];

fn unknown_option(command: &str, option: &str, format: OutputFormat, known: &[&str]) -> i32 {
    let mut candidates: Vec<&str> = known.to_vec();
    for flag in GLOBAL_FLAGS {
        if !candidates.contains(flag) {
            candidates.push(flag);
        }
    }
    let suggestion = suggest(option, &candidates);
    let mut error = StructuredError::new(
        ErrorClass::InvalidInput,
        format!("unknown option {option:?} for `{command}`"),
    );
    if let Some(suggestion) = suggestion {
        error = error.with_recovery(format!(
            "did you mean `{suggestion}`? run `tekmerion help {command}`"
        ));
    } else {
        error = error.with_recovery(format!("run `tekmerion help {command}`"));
    }
    emit_error(format, &error)
}

fn parse_memory_limit(value: &str) -> Result<u64, StructuredError> {
    let text = value.trim().to_ascii_lowercase();
    if text.is_empty() {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "--memory-limit requires a value",
        ));
    }
    let (number, multiplier) = if let Some(prefix) = text
        .strip_suffix("kib")
        .or_else(|| text.strip_suffix("kb"))
        .or_else(|| text.strip_suffix('k'))
    {
        (prefix, 1024u64)
    } else if let Some(prefix) = text
        .strip_suffix("mib")
        .or_else(|| text.strip_suffix("mb"))
        .or_else(|| text.strip_suffix('m'))
    {
        (prefix, 1024u64 * 1024)
    } else if let Some(prefix) = text
        .strip_suffix("gib")
        .or_else(|| text.strip_suffix("gb"))
        .or_else(|| text.strip_suffix('g'))
    {
        (prefix, 1024u64 * 1024 * 1024)
    } else if let Some(prefix) = text
        .strip_suffix("bytes")
        .or_else(|| text.strip_suffix('b'))
    {
        (prefix, 1u64)
    } else {
        (text.as_str(), 1u64)
    };
    let number = number.trim();
    let parsed: u64 = number.parse().map_err(|_| {
        StructuredError::new(
            ErrorClass::InvalidInput,
            format!("invalid --memory-limit {value:?}; expected integer bytes or K/M/G suffix (e.g. 512M, 1G)"),
        )
        .with_recovery("pass --memory-limit 512M")
    })?;
    parsed
        .checked_mul(multiplier)
        .filter(|value| *value > 0)
        .ok_or_else(|| {
            StructuredError::new(
                ErrorClass::InvalidInput,
                format!("invalid --memory-limit {value:?}: must be a positive byte count"),
            )
        })
}

fn parse_timeout_ms(value: &str) -> Result<u64, StructuredError> {
    let text = value.trim().to_ascii_lowercase();
    if text.is_empty() {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "--timeout requires a value",
        ));
    }
    let (number, scale) = if let Some(prefix) = text.strip_suffix("ms") {
        (prefix, 1.0f64)
    } else if let Some(prefix) = text.strip_suffix('s') {
        (prefix, 1000.0f64)
    } else {
        (text.as_str(), 1000.0f64)
    };
    let parsed: f64 = number.trim().parse().map_err(|_| {
        StructuredError::new(
            ErrorClass::InvalidInput,
            format!("invalid --timeout {value:?}; expected e.g. 500ms, 5s or 5 (seconds)"),
        )
        .with_recovery("pass --timeout 5s or --timeout 500ms")
    })?;
    if !parsed.is_finite() || parsed < 0.0 {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            format!("invalid --timeout {value:?}: must be non-negative"),
        ));
    }
    Ok((parsed * scale).round() as u64)
}

// ---------------------------------------------------------------------------
// verify
// ---------------------------------------------------------------------------

fn cmd_verify(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, true) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let format = common.format;
    let known_flags = [
        "--kind",
        "--memory-limit",
        "--cpu-limit",
        "--timeout",
        "--dry-run",
        "--cache-explain",
        "--pause-after",
        "--stall-ms",
        "--notify",
        "--detach",
        "--run-id",
    ];
    let mut kind: Option<String> = None;
    let mut timeout_ms: Option<u64> = common.settings.timeout_ms;
    let mut memory_limit_bytes: Option<u64> = common.settings.memory_limit_bytes;
    let mut cpu_limit_ms: Option<u64> = None;
    let mut stall_ms: Option<u64> = common.settings.stall_ms;
    let mut notify: bool = common.settings.notify.unwrap_or(false);
    let mut dry_run = false;
    let mut cache_explain = false;
    let mut detach = false;
    let mut pause_after: Option<String> = None;
    let mut run_id: Option<String> = None;
    let mut target: Option<String> = None;
    let mut index = 0;
    let need = |args: &[String], index: usize, flag: &str| -> Result<String, StructuredError> {
        args.get(index + 1).cloned().ok_or_else(|| {
            StructuredError::new(
                ErrorClass::InvalidInput,
                format!("option {flag} requires a value"),
            )
            .with_recovery(format!("run `tekmerion help verify` for {flag}"))
        })
    };
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--kind" => match need(args, index, arg) {
                Ok(value) => {
                    if !value.eq_ignore_ascii_case("auto") && TargetKind::parse(&value).is_none() {
                        return emit_error(
                            format,
                            &StructuredError::new(
                                ErrorClass::InvalidInput,
                                format!("unknown --kind {value:?}; expected auto|certificate|claim|task|evidence-bundle"),
                            )
                            .with_recovery("use --kind certificate|claim|task|evidence-bundle"),
                        );
                    }
                    kind = Some(value);
                    index += 2;
                }
                Err(error) => return emit_error(format, &error),
            },
            "--timeout" => match need(args, index, arg).and_then(|v| parse_timeout_ms(&v)) {
                Ok(value) => {
                    timeout_ms = Some(value);
                    index += 2;
                }
                Err(error) => return emit_error(format, &error),
            },
            "--memory-limit" => match need(args, index, arg).and_then(|v| parse_memory_limit(&v)) {
                Ok(value) => {
                    memory_limit_bytes = Some(value);
                    index += 2;
                }
                Err(error) => return emit_error(format, &error),
            },
            "--cpu-limit" => match need(args, index, arg).and_then(|v| parse_timeout_ms(&v)) {
                Ok(value) => {
                    cpu_limit_ms = Some(value);
                    index += 2;
                }
                Err(error) => return emit_error(format, &error),
            },
            "--stall-ms" => match need(args, index, arg).and_then(|v| {
                v.parse::<u64>().map_err(|_| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("invalid --stall-ms {v:?}"),
                    )
                })
            }) {
                Ok(value) => {
                    stall_ms = Some(value);
                    index += 2;
                }
                Err(error) => return emit_error(format, &error),
            },
            "--pause-after" => match need(args, index, arg) {
                Ok(value) => {
                    pause_after = Some(value);
                    index += 2;
                }
                Err(error) => return emit_error(format, &error),
            },
            "--run-id" => match need(args, index, arg) {
                Ok(value) => {
                    run_id = Some(value);
                    index += 2;
                }
                Err(error) => return emit_error(format, &error),
            },
            "--dry-run" => {
                dry_run = true;
                index += 1;
            }
            "--cache-explain" => {
                cache_explain = true;
                index += 1;
            }
            "--notify" => {
                notify = true;
                index += 1;
            }
            "--detach" => {
                detach = true;
                index += 1;
            }
            other if other.starts_with('-') => {
                return unknown_option("verify", other, format, &known_flags);
            }
            positional => {
                if target.replace(positional.to_string()).is_some() {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "verify accepts exactly one target",
                        )
                        .with_recovery("pass one certificate/claim path or task id"),
                    );
                }
                index += 1;
            }
        }
    }
    let Some(target) = target else {
        return emit_error(
            format,
            &StructuredError::new(ErrorClass::InvalidInput, "verify requires a target")
                .with_recovery("example: tekmerion verify tests/fixtures/native/add_comm_8.cert"),
        );
    };
    let injected_delay_ms = std::env::var("TEKMERION_TEST_PHASE_DELAY_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok());
    let opts = VerifyOptions {
        repo_root: common.repo_root.clone(),
        state_dir: common.state_dir.clone(),
        kind,
        format,
        verbose: common.verbose,
        quiet: common.quiet,
        color_override: common.color,
        ascii: common.ascii,
        reduced_motion: common.reduced_motion,
        timeout_ms,
        memory_limit_bytes,
        cpu_limit_ms,
        pause_after,
        dry_run,
        cache_explain,
        detach,
        notify,
        stall_ms,
        injected_delay_ms,
        run_id_override: run_id,
        resume_run: None,
    };
    if detach {
        return spawn_detached(&opts, &target, format);
    }
    verify::verify_cli(opts, &target)
}

fn spawn_detached(opts: &VerifyOptions, target: &str, format: OutputFormat) -> i32 {
    if let Err(error) = fs::create_dir_all(&opts.state_dir) {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::Internal,
                format!(
                    "cannot create state dir {}: {error}",
                    opts.state_dir.display()
                ),
            ),
        );
    }
    let now = now_unix_ms();
    let id_hash = sha256::hex(format!("{target}:{now}:{}", std::process::id()).as_bytes());
    let run_id = format!("run-{now}-detach-{}", &id_hash[..10]);
    if let Err(error) = validate_run_id(&run_id) {
        return emit_error(format, &StructuredError::new(ErrorClass::Internal, error));
    }
    let log_path = opts.state_dir.join(format!("detached-{run_id}.log"));
    let log_file = match fs::File::create(&log_path) {
        Ok(file) => file,
        Err(error) => {
            return emit_error(
                format,
                &StructuredError::new(
                    ErrorClass::Internal,
                    format!("cannot create detach log {}: {error}", log_path.display()),
                ),
            )
        }
    };
    let exe = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            return emit_error(
                format,
                &StructuredError::new(
                    ErrorClass::Internal,
                    format!("cannot resolve current executable: {error}"),
                ),
            )
        }
    };
    let mut command = Command::new(exe);
    command
        .arg("verify")
        .arg(target)
        .arg("--repo")
        .arg(&opts.repo_root)
        .arg("--state-dir")
        .arg(&opts.state_dir)
        .arg("--format")
        .arg(OutputFormat::Json.as_str())
        .arg("--run-id")
        .arg(&run_id)
        .arg("--quiet");
    if let Some(kind) = &opts.kind {
        command.arg("--kind").arg(kind);
    }
    if let Some(timeout) = opts.timeout_ms {
        command.arg("--timeout").arg(format!("{timeout}ms"));
    }
    if let Some(limit) = opts.memory_limit_bytes {
        command.arg("--memory-limit").arg(limit.to_string());
    }
    if let Some(limit) = opts.cpu_limit_ms {
        command.arg("--cpu-limit").arg(format!("{limit}ms"));
    }
    if let Some(stall) = opts.stall_ms {
        command.arg("--stall-ms").arg(stall.to_string());
    }
    if let Some(pause) = &opts.pause_after {
        command.arg("--pause-after").arg(pause);
    }
    if opts.cache_explain {
        command.arg("--cache-explain");
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(
            log_file
                .try_clone()
                .unwrap_or_else(|_| fs::File::create(&log_path).unwrap()),
        ))
        .stderr(Stdio::from(log_file));
    use std::os::unix::process::CommandExt;
    command.process_group(0);
    let child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return emit_error(
                format,
                &StructuredError::new(
                    ErrorClass::Refused,
                    format!("cannot spawn detached worker: {error}"),
                ),
            )
        }
    };
    let pid = child.id();
    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str("tekmerion.detach/1".to_string()));
    map.insert("run_id".into(), Json::Str(run_id.clone()));
    map.insert("pid".into(), Json::Num(pid as f64));
    map.insert("process_group".into(), Json::Num(pid as f64));
    map.insert(
        "log_path".into(),
        Json::Str(log_path.to_string_lossy().into_owned()),
    );
    map.insert(
        "inspect_command".into(),
        Json::Str(format!("tekmerion runs inspect {run_id}")),
    );
    map.insert(
        "resume_command".into(),
        Json::Str(format!("tekmerion runs resume {run_id}")),
    );
    map.insert(
        "stop_command".into(),
        Json::Str(format!("tekmerion runs stop {run_id}")),
    );
    map.insert(
        "note".into(),
        Json::Str(
            "child runs in its own process group with stdout/stderr redirected to the detach log; journal/result are under the run state dir"
                .to_string(),
        ),
    );
    let doc = Json::Obj(map);
    println!("{}", json::encode(&doc));
    0
}

// ---------------------------------------------------------------------------
// runs
// ---------------------------------------------------------------------------

fn cmd_runs(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let format = common.format;
    let Some(sub) = args.first().map(String::as_str) else {
        return emit_error(
            format,
            &StructuredError::new(ErrorClass::InvalidInput, "runs requires a subcommand")
                .with_recovery("usage: tekmerion runs list|inspect <run-id>|resume <run-id>|replay <run-id>|stop <run-id>"),
        );
    };
    let store = RunStore::new(&common.state_dir);
    match sub {
        "list" => {
            let mut include_events = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--events" => {
                        include_events = true;
                        index += 1;
                    }
                    other if other.starts_with('-') => {
                        return unknown_option(
                            "runs list",
                            other,
                            format,
                            &["--format", "--events"],
                        );
                    }
                    other => {
                        return emit_error(
                            format,
                            &StructuredError::new(
                                ErrorClass::InvalidInput,
                                format!("unexpected argument {other:?}"),
                            ),
                        )
                    }
                }
            }
            let _ = include_events;
            match verify::list_runs_json(&store) {
                Ok(doc) => {
                    print_list(&doc, format, common.quiet);
                    0
                }
                Err(error) => emit_error(format, &error),
            }
        }
        "compare" => {
            let selectors: Vec<String> = args
                .iter()
                .skip(1)
                .filter(|arg| !arg.starts_with('-'))
                .cloned()
                .collect();
            for arg in args.iter().skip(1) {
                if arg.starts_with('-') {
                    return unknown_option("runs compare", arg, format, &["--format"]);
                }
            }
            if selectors.len() != 2 {
                return emit_error(
                    format,
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        "runs compare requires two run ids",
                    )
                    .with_recovery("usage: tekmerion runs compare <run-id-a> <run-id-b>"),
                );
            }
            match verify::compare_runs_json(&store, &selectors[0], &selectors[1]) {
                Ok(doc) => {
                    match format {
                        OutputFormat::Human => print!("{}", verify::render_compare_human(&doc)),
                        OutputFormat::Json | OutputFormat::Ndjson => {
                            println!("{}", json::encode(&doc))
                        }
                    }
                    0
                }
                Err(error) => emit_error(format, &error),
            }
        }
        "inspect" | "replay" | "resume" | "stop" => {
            let mut selector: Option<String> = None;
            let mut include_events = common.verbose;
            let mut replay = sub == "replay";
            let mut html: Option<String> = None;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--events" | "--include-events" => {
                        include_events = true;
                        index += 1;
                    }
                    "--replay" => {
                        replay = true;
                        index += 1;
                    }
                    "--no-replay" => {
                        replay = false;
                        index += 1;
                    }
                    "--html" => match args.get(index + 1) {
                        Some(path) => {
                            html = Some(path.clone());
                            index += 2;
                        }
                        None => {
                            return emit_error(
                                format,
                                &StructuredError::new(
                                    ErrorClass::InvalidInput,
                                    "--html requires a path",
                                ),
                            )
                        }
                    },
                    other if other.starts_with('-') => {
                        return unknown_option(
                            &format!("runs {sub}"),
                            other,
                            format,
                            &["--events", "--replay", "--no-replay", "--html", "--format"],
                        );
                    }
                    other => {
                        if selector.replace(other.to_string()).is_some() {
                            return emit_error(
                                format,
                                &StructuredError::new(
                                    ErrorClass::InvalidInput,
                                    "runs subcommand accepts one run id",
                                ),
                            );
                        }
                        index += 1;
                    }
                }
            }
            let Some(selector) = selector else {
                return emit_error(
                    format,
                    &StructuredError::new(ErrorClass::InvalidInput, "runs requires a run id")
                        .with_recovery("list runs with `tekmerion runs list`"),
                );
            };
            if sub == "resume" {
                let mut opts = VerifyOptions::new(&common.repo_root, &common.state_dir);
                opts.format = format;
                opts.verbose = common.verbose;
                opts.quiet = common.quiet;
                opts.color_override = common.color;
                opts.ascii = common.ascii;
                opts.reduced_motion = common.reduced_motion;
                opts.resume_run = Some(selector.clone());
                return verify::resume_cli(opts, &selector);
            }
            if sub == "stop" {
                return run_stop(&store, &selector, format);
            }
            if sub == "replay" {
                match verify::replay_run_json(&store, &selector) {
                    Ok(doc) => {
                        print_doc(&doc, format, common.quiet, false);
                        0
                    }
                    Err(error) => emit_error(format, &error),
                }
            } else {
                match verify::inspect_run_json(&store, &selector, include_events, replay || true) {
                    Ok(doc) => {
                        if let Some(path) = &html {
                            let html_text = cli_support::print_verify_html(&doc);
                            if let Err(error) = write_file_any(path, &html_text) {
                                return emit_error(
                                    format,
                                    &StructuredError::new(ErrorClass::Refused, error),
                                );
                            }
                        }
                        print_doc(&doc, format, common.quiet, true);
                        0
                    }
                    Err(error) => emit_error(format, &error),
                }
            }
        }
        other => {
            let suggestion = suggest(
                other,
                &["list", "inspect", "resume", "replay", "stop", "compare"],
            );
            let mut error = StructuredError::new(
                ErrorClass::InvalidInput,
                format!("unknown runs subcommand {other:?}"),
            )
            .with_recovery("usage: tekmerion runs list|inspect|resume|replay|stop");
            if let Some(suggestion) = suggestion {
                error = error.with_recovery(format!(
                    "did you mean `runs {suggestion}`? usage: tekmerion runs list|inspect|resume|replay|stop"
                ));
            }
            emit_error(format, &error)
        }
    }
}

fn run_stop(store: &RunStore, selector: &str, format: OutputFormat) -> i32 {
    let (meta, _paths) = match store.resolve_run(selector) {
        Ok(found) => found,
        Err(message) => {
            return emit_error(
                format,
                &StructuredError::new(ErrorClass::NotFound, message)
                    .with_recovery("list runs with `tekmerion runs list`"),
            )
        }
    };
    let alive_before = proc::process_alive(meta.pid);
    let sent = if alive_before {
        proc::signal_process_group(meta.pid as i32, libc::SIGTERM)
            || proc::signal_process_group(meta.pid as i32, libc::SIGTERM)
    } else {
        false
    };
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        Json::Str("tekmerion.run-stop/1".to_string()),
    );
    map.insert("run_id".into(), Json::Str(meta.run_id.clone()));
    map.insert("pid".into(), Json::Num(meta.pid as f64));
    map.insert("process_alive_before".into(), Json::Bool(alive_before));
    map.insert("signal".into(), Json::Str("SIGTERM".to_string()));
    map.insert("sent".into(), Json::Bool(sent));
    map.insert(
        "note".into(),
        Json::Str(
            "SIGTERM sent to the recorded process group (pgid=pid for detached children) and pid; graceful stop is recorded by the child's signal handler at its next consistent boundary"
                .to_string(),
        ),
    );
    print_doc(&Json::Obj(map), format, false, false);
    0
}

fn print_list(doc: &Json, format: OutputFormat, quiet: bool) {
    match format {
        OutputFormat::Human => {
            if !quiet {
                print!("{}", verify::render_runs_human(doc));
            }
        }
        OutputFormat::Json => println!("{}", json::encode(doc)),
        OutputFormat::Ndjson => {
            if let Some(Json::Arr(runs)) = doc.get("runs") {
                for run in runs {
                    println!("{}", json::encode(run));
                }
            }
        }
    }
}

fn print_doc(doc: &Json, format: OutputFormat, quiet: bool, inspect: bool) {
    match format {
        OutputFormat::Human => {
            if quiet {
                return;
            }
            if doc.get("schema").and_then(Json::as_str) == Some("tekmerion.run-inspect/1")
                && inspect
            {
                print!("{}", verify::render_inspect_human(doc, true));
            } else {
                println!("{}", json::encode(doc));
            }
        }
        OutputFormat::Json => println!("{}", json::encode(doc)),
        OutputFormat::Ndjson => println!("{}", json::encode(doc)),
    }
}

// ---------------------------------------------------------------------------
// explain
// ---------------------------------------------------------------------------

fn cmd_explain(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let format = common.format;
    let mut search: Option<String> = None;
    let mut selector: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--search" => match args.get(index + 1) {
                Some(value) => {
                    search = Some(value.clone());
                    index += 2;
                }
                None => {
                    return emit_error(
                        format,
                        &StructuredError::new(ErrorClass::InvalidInput, "--search requires text"),
                    )
                }
            },
            other if other.starts_with('-') => {
                return unknown_option("explain", other, format, &["--search", "--format"]);
            }
            other => {
                if selector.replace(other.to_string()).is_some() {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "explain accepts one obstruction id",
                        ),
                    );
                }
                index += 1;
            }
        }
    }
    if let Some(query) = search.or_else(|| selector.clone().filter(|s| s.starts_with("search:"))) {
        let query = query.trim_start_matches("search:");
        return match failure_explain::search_diagnostics(&common.repo_root, query, 50) {
            Ok(doc) => {
                render_json_or_human(&doc, format, |_| {
                    let mut out = String::new();
                    out.push_str(&format!("search {:?}:\n", query));
                    if let Some(Json::Arr(matches)) = doc.get("matches") {
                        for item in matches {
                            out.push_str(&format!(
                                "  [{}] {} {}\n",
                                item.get("source").and_then(Json::as_str).unwrap_or("?"),
                                item.get("id").and_then(Json::as_str).unwrap_or("?"),
                                item.get("snippet")
                                    .or_else(|| item.get("status"))
                                    .and_then(Json::as_str)
                                    .unwrap_or("")
                            ));
                        }
                    }
                    out
                });
                0
            }
            Err(error) => emit_error(
                format,
                &StructuredError::new(ErrorClass::InvalidInput, error),
            ),
        };
    }
    let Some(selector) = selector else {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "explain requires an obstruction id",
            )
            .with_recovery("example: tekmerion explain 0180002735f9"),
        );
    };
    match failure_explain::explain_failure(&common.repo_root, &selector) {
        Ok(doc) => {
            render_json_or_human(&doc, format, |_| {
                failure_explain::render_explain_human(&doc)
            });
            0
        }
        Err(message) => {
            if let Some(rest) = message.strip_prefix("not-found:") {
                emit_error(
                    format,
                    &StructuredError::new(
                        ErrorClass::NotFound,
                        format!("obstruction id {rest:?} not found in research/failures"),
                    )
                    .with_recovery("search with `tekmerion diagnostics --search <text>` or inspect research/failures/index.json ids"),
                )
            } else if let Some(rest) = message.strip_prefix("ambiguous:") {
                let mut parts = rest.splitn(2, ':');
                let selector = parts.next().unwrap_or("");
                let candidates = parts.next().unwrap_or("");
                emit_error(
                    format,
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("obstruction id prefix {selector:?} is ambiguous"),
                    )
                    .with_recovery("use a longer prefix or the exact id")
                    .with_detail(Json::Str(candidates.to_string())),
                )
            } else {
                emit_error(format, &StructuredError::new(ErrorClass::Internal, message))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// capabilities
// ---------------------------------------------------------------------------

fn cmd_capabilities(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let mut format = common.format;
    for arg in args {
        match arg.as_str() {
            "--json" => format = OutputFormat::Json,
            other if other.starts_with('-') => {
                return unknown_option("capabilities", other, format, &["--format", "--json"]);
            }
            other => {
                return emit_error(
                    format,
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("unexpected argument {other:?}"),
                    ),
                );
            }
        }
    }
    let doc = cli_support::capabilities_json(&common.repo_root);
    match format {
        OutputFormat::Human => print!("{}", cli_support::render_capabilities_human()),
        OutputFormat::Json | OutputFormat::Ndjson => println!("{}", json::encode(&doc)),
    }
    0
}

// ---------------------------------------------------------------------------
// coverage
// ---------------------------------------------------------------------------

fn cmd_coverage(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let format = common.format;
    let mut filters = CoverageFilters::default();
    let mut include_rows = false;
    let mut include_leverage = true;
    let mut deps: Option<String> = None;
    let mut html: Option<String> = None;
    let mut watch = false;
    let mut watch_interval_ms: u64 = 1000;
    let mut watch_iterations: Option<u64> = std::env::var("TEKMERION_WATCH_ITERATIONS")
        .ok()
        .and_then(|v| v.trim().parse().ok());
    let mut index = 0;
    let value_flag =
        |args: &[String], index: usize, flag: &str| -> Result<String, StructuredError> {
            args.get(index + 1).cloned().ok_or_else(|| {
                StructuredError::new(
                    ErrorClass::InvalidInput,
                    format!("option {flag} requires a value"),
                )
                .with_recovery("run `tekmerion help coverage`")
            })
        };
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--arch" => match value_flag(args, index, arg) {
                Ok(v) => {
                    filters.arch = Some(v);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--family" => match value_flag(args, index, arg) {
                Ok(v) => {
                    filters.family = Some(v);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--op" => match value_flag(args, index, arg) {
                Ok(v) => {
                    filters.op = Some(v);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--status" => match value_flag(args, index, arg) {
                Ok(v) => {
                    filters.status = Some(v);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--solver" => match value_flag(args, index, arg) {
                Ok(v) => {
                    filters.solver = Some(v);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--provenance" => match value_flag(args, index, arg) {
                Ok(v) => {
                    filters.provenance = Some(v);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--construction" => match value_flag(args, index, arg) {
                Ok(v) => {
                    filters.construction = Some(v);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--search" => match value_flag(args, index, arg) {
                Ok(v) => {
                    filters.search = Some(v);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--rows" => {
                include_rows = true;
                index += 1;
            }
            "--leverage" => {
                include_leverage = true;
                index += 1;
            }
            "--no-leverage" => {
                include_leverage = false;
                index += 1;
            }
            "--deps" => match value_flag(args, index, arg) {
                Ok(v) => {
                    deps = Some(v);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--html" => match value_flag(args, index, arg) {
                Ok(v) => {
                    html = Some(v);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--watch" => {
                watch = true;
                index += 1;
            }
            "--watch-interval-ms" => match value_flag(args, index, arg).and_then(|v| {
                v.parse::<u64>().map_err(|_| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("invalid --watch-interval-ms {v:?}"),
                    )
                })
            }) {
                Ok(v) => {
                    watch_interval_ms = v.clamp(84, 60_000);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--watch-iterations" => match value_flag(args, index, arg).and_then(|v| {
                v.parse::<u64>().map_err(|_| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("invalid --watch-iterations {v:?}"),
                    )
                })
            }) {
                Ok(v) => {
                    watch_iterations = Some(v.max(1));
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--obstruction-class"
            | "--method"
            | "--cert-status"
            | "--certificate-status"
            | "--proof-method" => {
                let facet = arg.trim_start_matches("--");
                return emit_error(
                    format,
                    &StructuredError::new(
                        ErrorClass::Unsupported,
                        format!("coverage facet {facet:?} is not available in research/axis-a/coverage.csv"),
                    )
                    .with_recovery(
                        "available filters: --arch --family --op --status --solver --provenance --construction --search; \
                         obstruction/method/certificate-status facets are listed under facets_unavailable and require the T11.131 port",
                    ),
                );
            }
            other if other.starts_with('-') => {
                return unknown_option(
                    "coverage",
                    other,
                    format,
                    &[
                        "--arch",
                        "--family",
                        "--op",
                        "--status",
                        "--solver",
                        "--provenance",
                        "--construction",
                        "--search",
                        "--rows",
                        "--leverage",
                        "--no-leverage",
                        "--deps",
                        "--html",
                        "--watch",
                        "--watch-interval-ms",
                        "--watch-iterations",
                    ],
                );
            }
            other => {
                return emit_error(
                    format,
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("unexpected argument {other:?}"),
                    )
                    .with_recovery("run `tekmerion help coverage`"),
                );
            }
        }
    }

    let iterations = if watch { watch_iterations } else { Some(1) };
    let mut iteration = 0u64;
    loop {
        let dashboard = match coverage::build_dashboard(
            &common.repo_root,
            &filters,
            include_rows || html.is_some(),
            include_leverage,
            deps.as_deref(),
        ) {
            Ok(doc) => doc,
            Err(error) => {
                return emit_error(
                    format,
                    &StructuredError::new(ErrorClass::Internal, error)
                        .with_recovery("run from the repository root or pass --repo <repo>"),
                )
            }
        };
        if let Some(path) = &html {
            let html_text = coverage::render_html(&dashboard, "Tekmerion coverage dashboard");
            if let Err(error) = write_file_any(path, &html_text) {
                return emit_error(format, &StructuredError::new(ErrorClass::Refused, error));
            }
            if !common.quiet && format == OutputFormat::Human {
                eprintln!("coverage HTML written to {path}");
            }
        }
        match format {
            OutputFormat::Human => {
                print!(
                    "{}",
                    coverage::render_dashboard_human(&dashboard, common.verbose)
                );
                if watch {
                    println!("# watch tick {}", iteration + 1);
                }
            }
            OutputFormat::Json => println!("{}", json::encode(&dashboard)),
            OutputFormat::Ndjson => {
                if let Some(Json::Arr(rows)) = dashboard.get("rows") {
                    for row in rows {
                        println!("{}", json::encode(row));
                    }
                } else {
                    println!("{}", json::encode(&dashboard));
                }
            }
        }
        let _ = std::io::stdout().flush();
        iteration += 1;
        if let Some(limit) = iterations {
            if iteration >= limit {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(watch_interval_ms));
    }
    0
}

// ---------------------------------------------------------------------------
// doctor / completion / config / stats / diagnostics / deps / bench
// ---------------------------------------------------------------------------

fn cmd_doctor(global: &GlobalArgs, args: &[String]) -> i32 {
    let repo_root = resolve_repo(global);
    let format = match &global.format {
        Some(value) => match OutputFormat::parse(value) {
            Some(format) => format,
            None => {
                return emit_error(
                    OutputFormat::Human,
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("unknown format {value:?}"),
                    ),
                )
            }
        },
        None => OutputFormat::Human,
    };
    for arg in args {
        if arg.starts_with('-') && arg != "--format" && arg != "--json" {
            return unknown_option("doctor", arg, format, &["--format", "--json"]);
        }
        if arg == "--json" {
            // The `--json` flag is an accepted alias for `--format json` only
            // when it appears as a standalone argument.
        }
    }
    let json_alias = args.iter().any(|arg| arg == "--json");
    let format = if json_alias {
        OutputFormat::Json
    } else {
        format
    };
    let state_dir = match &global.state_dir {
        Some(value) => PathBuf::from(value),
        None => RunStore::resolve(None),
    };
    let doc = doctor::doctor_json(&repo_root, &state_dir);
    match format {
        OutputFormat::Human => print!("{}", doctor::render_doctor_human(&doc)),
        OutputFormat::Json | OutputFormat::Ndjson => println!("{}", json::encode(&doc)),
    }
    doctor::doctor_exit_code(&doc)
}

fn cmd_completion(global: &GlobalArgs, args: &[String]) -> i32 {
    let format = scraped_format(args);
    let _ = global;
    let shell = args.first().map(String::as_str).unwrap_or("");
    match cli_support::completion_script(shell) {
        Ok(script) => {
            print!("{script}");
            0
        }
        Err(error) => emit_error(
            format,
            &StructuredError::new(ErrorClass::InvalidInput, error)
                .with_recovery("usage: tekmerion completion bash|zsh|fish"),
        ),
    }
}

fn cmd_config(global: &GlobalArgs, args: &[String]) -> i32 {
    let format_hint = scraped_format(args);
    let sub = args.first().map(String::as_str).unwrap_or("show");
    if sub != "show" {
        let suggestion = suggest(sub, &["show"]);
        let mut error = StructuredError::new(
            ErrorClass::InvalidInput,
            format!("unknown config subcommand {sub:?}"),
        )
        .with_recovery("usage: tekmerion config show [--format human|json]");
        if let Some(suggestion) = suggestion {
            error = error.with_recovery(format!("did you mean `config {suggestion}`?"));
        }
        return emit_error(format_hint, &error);
    }
    let common = match resolve_common(global, true) {
        Ok(common) => common,
        Err(error) => return emit_error(format_hint, &error),
    };
    let mut doc = common.config.to_json();
    if let Json::Obj(map) = &mut doc {
        map.insert(
            "selected_profile".into(),
            Json::Str(common.profile_name.clone()),
        );
        map.insert("effective_profile".into(), common.settings.to_json());
        map.insert("environment".into(), cli_config::env_diagnostics());
        map.insert(
            "state_dir".into(),
            Json::Str(common.state_dir.to_string_lossy().into_owned()),
        );
        map.insert(
            "repo_root".into(),
            Json::Str(common.repo_root.to_string_lossy().into_owned()),
        );
        map.insert(
            "format".into(),
            Json::Str(common.format.as_str().to_string()),
        );
        map.insert("verbose".into(), Json::Bool(common.verbose));
        map.insert("quiet".into(), Json::Bool(common.quiet));
    }
    render_json_or_human(&doc, common.format, |_| {
        let mut out = String::new();
        out.push_str(&format!(
            "config: {}\nprofile: {}\nstate_dir: {}\nformat: {}\n",
            common
                .config
                .path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| "(none; defaults)".to_string()),
            common.profile_name,
            common.state_dir.display(),
            common.format.as_str()
        ));
        out.push_str(&format!(
            "effective_profile: {}\n",
            json::encode(&common.settings.to_json())
        ));
        out.push_str(&format!(
            "environment: {}\n",
            json::encode(&cli_config::env_diagnostics())
        ));
        out
    });
    0
}

fn cmd_stats(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    for arg in args {
        if arg.starts_with('-') {
            return unknown_option("stats", arg, common.format, &["--format"]);
        }
    }
    let store = RunStore::new(&common.state_dir);
    match cli_support::stats_json(&store) {
        Ok(doc) => {
            render_json_or_human(&doc, common.format, |_| {
                cli_support::render_stats_human(&doc)
            });
            0
        }
        Err(error) => emit_error(
            common.format,
            &StructuredError::new(ErrorClass::Internal, error),
        ),
    }
}

fn cmd_diagnostics(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let mut query: Option<String> = None;
    let mut limit = 50usize;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--search" | "-s" => match args.get(index + 1) {
                Some(value) => {
                    query = Some(value.clone());
                    index += 2;
                }
                None => {
                    return emit_error(
                        common.format,
                        &StructuredError::new(ErrorClass::InvalidInput, "--search requires text"),
                    )
                }
            },
            "--limit" => match args.get(index + 1).and_then(|v| v.parse::<usize>().ok()) {
                Some(value) => {
                    limit = value.clamp(1, 500);
                    index += 2;
                }
                None => {
                    return emit_error(
                        common.format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "--limit requires a positive integer",
                        ),
                    )
                }
            },
            other if other.starts_with('-') => {
                return unknown_option(
                    "diagnostics",
                    other,
                    common.format,
                    &["--search", "--limit", "--format"],
                );
            }
            other => {
                if query.replace(other.to_string()).is_some() {
                    return emit_error(
                        common.format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "diagnostics accepts one search query",
                        ),
                    );
                }
                index += 1;
            }
        }
    }
    let Some(query) = query else {
        return emit_error(
            common.format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "diagnostics requires --search <text>",
            )
            .with_recovery("example: tekmerion diagnostics --search resource_exhaustion"),
        );
    };
    match failure_explain::search_diagnostics(&common.repo_root, &query, limit) {
        Ok(doc) => {
            render_json_or_human(&doc, common.format, |_| {
                let mut out = String::new();
                out.push_str(&format!("search {:?}:\n", query));
                if let Some(Json::Arr(matches)) = doc.get("matches") {
                    for item in matches {
                        out.push_str(&format!(
                            "  [{}] {} {}\n",
                            item.get("source").and_then(Json::as_str).unwrap_or("?"),
                            item.get("id").and_then(Json::as_str).unwrap_or("?"),
                            item.get("snippet")
                                .or_else(|| item.get("status"))
                                .and_then(Json::as_str)
                                .unwrap_or("")
                        ));
                    }
                }
                out
            });
            0
        }
        Err(error) => emit_error(
            common.format,
            &StructuredError::new(ErrorClass::InvalidInput, error),
        ),
    }
}

fn cmd_deps(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let mut selector: Option<String> = None;
    for arg in args {
        if arg.starts_with('-') {
            return unknown_option("deps", arg, common.format, &["--format"]);
        }
        if selector.replace(arg.clone()).is_some() {
            return emit_error(
                common.format,
                &StructuredError::new(ErrorClass::InvalidInput, "deps accepts one target"),
            );
        }
    }
    let Some(selector) = selector else {
        return emit_error(
            common.format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "deps requires a task id or capability name",
            )
            .with_recovery("example: tekmerion deps arm.bignum_add.BIGNUM_ADD_CORRECT"),
        );
    };
    let rows = coverage::load_rows(&common.repo_root).unwrap_or_default();
    if rows.iter().any(|row| row.task == selector) {
        match verify::task_summary_json(&common.repo_root, &selector) {
            Ok(doc) => {
                render_json_or_human(&doc, common.format, |_| {
                    let mut out = String::new();
                    out.push_str(&format!("dependencies for task {selector}\n"));
                    out.push_str(&format!("  {}\n", json::encode(&doc)));
                    out
                });
                return 0;
            }
            Err(error) => {
                return emit_error(
                    common.format,
                    &StructuredError::new(ErrorClass::Internal, error),
                )
            }
        }
    }
    // Capability dependency exploration from coverage-frontier.
    let frontier_path = common.repo_root.join(coverage::COVERAGE_FRONTIER);
    match fs::read(&frontier_path)
        .map_err(|error| format!("cannot read {}: {error}", frontier_path.display()))
        .and_then(|bytes| json::parse(&bytes).map_err(|error| format!("invalid JSON: {error}")))
    {
        Ok(frontier) => {
            let doc = coverage::dependency_exploration(&frontier, &selector);
            let found = doc
                .get("node")
                .and_then(|node| node.get("id"))
                .and_then(Json::as_str)
                .is_some();
            if !found {
                return emit_error(
                    common.format,
                    &StructuredError::new(
                        ErrorClass::NotFound,
                        format!("{selector:?} is neither a coverage task id nor a capability id"),
                    )
                    .with_recovery("task ids look like arch.op.THEOREM; capability ids are listed in coverage --format json")
                    .with_detail(doc),
                );
            }
            render_json_or_human(&doc, common.format, |_| {
                format!(
                    "capability dependency exploration:\n  {}\n",
                    json::encode(&doc)
                )
            });
            0
        }
        Err(error) => emit_error(
            common.format,
            &StructuredError::new(ErrorClass::NotFound, error),
        ),
    }
}

fn cmd_bench(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let mut iterations: u32 = 5;
    let mut fixture: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--iterations" => match args.get(index + 1).and_then(|v| v.parse::<u32>().ok()) {
                Some(value) => {
                    iterations = value.clamp(1, 1000);
                    index += 2;
                }
                None => {
                    return emit_error(
                        common.format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "--iterations requires a positive integer",
                        ),
                    )
                }
            },
            "--fixture" => match args.get(index + 1) {
                Some(value) => {
                    fixture = Some(value.clone());
                    index += 2;
                }
                None => {
                    return emit_error(
                        common.format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "--fixture requires a path",
                        ),
                    )
                }
            },
            other if other.starts_with('-') => {
                return unknown_option(
                    "bench",
                    other,
                    common.format,
                    &["--iterations", "--fixture"],
                );
            }
            other => {
                return emit_error(
                    common.format,
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("unexpected argument {other:?}"),
                    ),
                )
            }
        }
    }
    let fixture_path = match fixture {
        Some(value) => {
            let path = PathBuf::from(&value);
            if path.is_absolute() {
                path
            } else {
                common.repo_root.join(path)
            }
        }
        None => common
            .repo_root
            .join("tests/fixtures/native/sub_add_64.cert"),
    };
    match cli_support::benchmark_overhead(&fixture_path, iterations, &common.state_dir) {
        Ok(doc) => {
            match common.format {
                OutputFormat::Human => {
                    print!(
                        "benchmark on {} ({} bytes, {} iteration(s))\n",
                        doc.get("fixture").and_then(Json::as_str).unwrap_or("?"),
                        doc.get("fixture_bytes")
                            .map(coverage::json_display)
                            .unwrap_or_default(),
                        doc.get("iterations")
                            .map(coverage::json_display)
                            .unwrap_or_default()
                    );
                    for key in ["uninstrumented", "instrumented"] {
                        if let Some(stats) = doc.get(key) {
                            print!(
                                "  {key}: mean={}ms median={}ms min={}ms max={}ms\n",
                                stats
                                    .get("mean_ms")
                                    .map(coverage::json_display)
                                    .unwrap_or_default(),
                                stats
                                    .get("median_ms")
                                    .map(coverage::json_display)
                                    .unwrap_or_default(),
                                stats
                                    .get("min_ms")
                                    .map(coverage::json_display)
                                    .unwrap_or_default(),
                                stats
                                    .get("max_ms")
                                    .map(coverage::json_display)
                                    .unwrap_or_default()
                            );
                        }
                    }
                    print!(
                        "  overhead: mean={}% median={}% target<{}% meets_target={}\n",
                        doc.get("overhead_mean_percent")
                            .map(coverage::json_display)
                            .unwrap_or_default(),
                        doc.get("overhead_median_percent")
                            .map(coverage::json_display)
                            .unwrap_or_default(),
                        doc.get("target_percent")
                            .map(coverage::json_display)
                            .unwrap_or_default(),
                        doc.get("meets_target")
                            .map(coverage::json_display)
                            .unwrap_or_default()
                    );
                }
                OutputFormat::Json | OutputFormat::Ndjson => println!("{}", json::encode(&doc)),
            }
            0
        }
        Err(error) => emit_error(
            common.format,
            &StructuredError::new(ErrorClass::Internal, error),
        ),
    }
}

// ---------------------------------------------------------------------------
// search / schema / status / inspect / diff / internal completion helper
// ---------------------------------------------------------------------------

fn cmd_search(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let mut format = common.format;
    let mut json_alias = false;
    let mut query: Option<String> = None;
    let mut limit = cli_discovery::SEARCH_DEFAULT_LIMIT;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json_alias = true;
                index += 1;
            }
            "--limit" => {
                let Some(value) = args.get(index + 1) else {
                    return emit_error(
                        format,
                        &StructuredError::new(ErrorClass::InvalidInput, "--limit requires a value")
                            .with_recovery("pass --limit <n> with n >= 1"),
                    );
                };
                match value.trim().parse::<usize>() {
                    Ok(parsed) if parsed >= 1 => {
                        limit = parsed;
                        index += 2;
                    }
                    _ => {
                        return emit_error(
                            format,
                            &StructuredError::new(
                                ErrorClass::InvalidInput,
                                format!("invalid --limit {value:?}; expected a positive integer"),
                            )
                            .with_recovery("pass --limit 1 or a larger integer"),
                        );
                    }
                }
            }
            other if other.starts_with('-') => {
                return unknown_option("search", other, format, &["--limit", "--json"]);
            }
            other => {
                if query.replace(other.to_string()).is_some() {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "search accepts exactly one query",
                        )
                        .with_recovery("quote a multi-word query"),
                    );
                }
                index += 1;
            }
        }
    }
    if json_alias {
        format = OutputFormat::Json;
    }
    let Some(query) = query else {
        return emit_error(
            format,
            &StructuredError::new(ErrorClass::InvalidInput, "search requires a query")
                .with_recovery("example: tekmerion search bignum --format json"),
        );
    };
    match cli_discovery::search_json(&common.repo_root, &query, limit) {
        Ok(doc) => {
            match format {
                OutputFormat::Human => print!("{}", cli_discovery::render_search_human(&doc)),
                OutputFormat::Json | OutputFormat::Ndjson => {
                    println!("{}", json::encode(&doc))
                }
            }
            0
        }
        Err(error) => {
            if error == "empty search query" {
                emit_error(
                    format,
                    &StructuredError::new(ErrorClass::InvalidInput, error)
                        .with_recovery("pass a non-empty query"),
                )
            } else if error.contains("cannot read")
                || error.contains("coverage")
                || error.contains("axis-a")
            {
                emit_error(
                    format,
                    &StructuredError::new(ErrorClass::NotFound, error)
                        .with_recovery("run from the repository root or pass --repo <repo>"),
                )
            } else {
                emit_error(format, &StructuredError::new(ErrorClass::Internal, error))
            }
        }
    }
}

fn cmd_schema(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let mut format = common.format;
    let mut json_alias = false;
    let mut list_flag = false;
    let mut spec: Option<String> = None;
    let mut positionals: Vec<String> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json_alias = true;
                index += 1;
            }
            "--list" => {
                list_flag = true;
                index += 1;
            }
            "--schema" => {
                let Some(value) = args.get(index + 1) else {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "--schema requires a schema id or filename",
                        )
                        .with_recovery("example: tekmerion schema --schema tekmerion.doctor/1"),
                    );
                };
                spec = Some(value.clone());
                index += 2;
            }
            other if other.starts_with('-') => {
                return unknown_option("schema", other, format, &["--list", "--schema", "--json"]);
            }
            other => {
                positionals.push(other.to_string());
                index += 1;
            }
        }
    }
    if json_alias {
        format = OutputFormat::Json;
    }
    let mut show_explicit = false;
    if !positionals.is_empty() {
        match positionals[0].as_str() {
            "list" => {
                list_flag = true;
                positionals.remove(0);
            }
            "show" => {
                show_explicit = true;
                positionals.remove(0);
            }
            _ => {}
        }
    }
    if positionals.len() > 1 {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "schema accepts at most one id or filename",
            )
            .with_recovery("usage: tekmerion schema [list] | <id-or-filename>"),
        );
    }
    if let Some(positional) = positionals.pop() {
        if list_flag || spec.is_some() {
            return emit_error(
                format,
                &StructuredError::new(
                    ErrorClass::InvalidInput,
                    "choose either schema listing or one schema selector",
                )
                .with_recovery("usage: tekmerion schema [list] | <id-or-filename>"),
            );
        }
        spec = Some(positional);
    }
    if spec.is_some() && list_flag {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "choose either --list or one schema selector",
            )
            .with_recovery("usage: tekmerion schema --list | --schema <id-or-filename>"),
        );
    }
    if show_explicit && spec.is_none() {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "schema show requires an id or filename",
            )
            .with_recovery("usage: tekmerion schema show <id-or-filename>"),
        );
    }
    match &spec {
        Some(selector) => match cli_discovery::show_schema_json(&common.repo_root, selector) {
            Ok(doc) => {
                println!("{}", json::encode(&doc));
                0
            }
            Err(error) => emit_error(format, &error.to_structured_error()),
        },
        None => match cli_discovery::schema_list_json(&common.repo_root) {
            Ok(doc) => {
                match format {
                    OutputFormat::Human => {
                        print!("{}", cli_discovery::render_schema_list_human(&doc))
                    }
                    OutputFormat::Json | OutputFormat::Ndjson => {
                        println!("{}", json::encode(&doc))
                    }
                }
                0
            }
            Err(error) => emit_error(format, &error.to_structured_error()),
        },
    }
}

fn cmd_status(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let mut format = common.format;
    let mut json_alias = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json_alias = true,
            other if other.starts_with('-') => {
                return unknown_option("status", other, format, &["--json"]);
            }
            other => {
                return emit_error(
                    format,
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("unexpected argument {other:?}"),
                    )
                    .with_recovery("usage: tekmerion status [--format human|json] [--json]"),
                );
            }
        }
    }
    if json_alias {
        format = OutputFormat::Json;
    }
    let doc = cli_discovery::status_json(&common.repo_root, &common.state_dir);
    match format {
        OutputFormat::Human => print!("{}", cli_discovery::render_status_human(&doc)),
        OutputFormat::Json | OutputFormat::Ndjson => println!("{}", json::encode(&doc)),
    }
    0
}

fn cmd_inspect(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let mut format = common.format;
    let mut json_alias = false;
    let mut kind: Option<String> = None;
    let mut include_events = false;
    let mut replay = false;
    let mut target: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json_alias = true;
                index += 1;
            }
            "--kind" => {
                let Some(value) = args.get(index + 1) else {
                    return emit_error(
                        format,
                        &StructuredError::new(ErrorClass::InvalidInput, "--kind requires a value")
                            .with_recovery(
                                "use --kind auto|run|certificate|claim|evidence-bundle|task",
                            ),
                    );
                };
                kind = Some(value.clone());
                index += 2;
            }
            "--events" => {
                include_events = true;
                index += 1;
            }
            "--replay" => {
                replay = true;
                index += 1;
            }
            other if other.starts_with('-') => {
                return unknown_option(
                    "inspect",
                    other,
                    format,
                    &["--kind", "--events", "--replay", "--json"],
                );
            }
            other => {
                if target.replace(other.to_string()).is_some() {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "inspect accepts exactly one target",
                        )
                        .with_recovery("usage: tekmerion inspect [--kind ...] <target>"),
                    );
                }
                index += 1;
            }
        }
    }
    if json_alias {
        format = OutputFormat::Json;
    }
    let Some(target) = target else {
        return emit_error(
            format,
            &StructuredError::new(ErrorClass::InvalidInput, "inspect requires a target")
                .with_recovery(
                "example: tekmerion inspect tests/fixtures/native/add_comm_8.cert --format json",
            ),
        );
    };
    match cli_discovery::inspect_target(
        &common.repo_root,
        &common.state_dir,
        &target,
        kind.as_deref(),
        include_events,
        replay,
    ) {
        Ok(doc) => {
            match format {
                OutputFormat::Human => print!("{}", cli_discovery::render_inspect_human(&doc)),
                OutputFormat::Json | OutputFormat::Ndjson => {
                    println!("{}", json::encode(&doc))
                }
            }
            0
        }
        Err(error) => emit_error(format, &error),
    }
}

fn cmd_diff(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(args), &error),
    };
    let mut format = common.format;
    let mut json_alias = false;
    let mut selectors: Vec<String> = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--json" => json_alias = true,
            other if other.starts_with('-') => {
                return unknown_option("diff", other, format, &["--json"]);
            }
            other => selectors.push(other.to_string()),
        }
    }
    if json_alias {
        format = OutputFormat::Json;
    }
    if selectors.len() != 2 {
        return emit_error(
            format,
            &StructuredError::new(ErrorClass::InvalidInput, "diff requires two run ids")
                .with_recovery("usage: tekmerion diff <run-id-a> <run-id-b>"),
        );
    }
    let store = RunStore::new(&common.state_dir);
    match verify::compare_runs_json(&store, &selectors[0], &selectors[1]) {
        Ok(doc) => {
            match format {
                OutputFormat::Human => print!("{}", verify::render_compare_human(&doc)),
                OutputFormat::Json | OutputFormat::Ndjson => {
                    println!("{}", json::encode(&doc))
                }
            }
            0
        }
        Err(error) => emit_error(format, &error),
    }
}

fn cmd_complete_internal(global: &GlobalArgs, args: &[String]) -> i32 {
    let repo_root = resolve_repo(global);
    let state_dir = RunStore::resolve(global.state_dir.as_deref());
    let Some(kind) = args.first() else {
        eprintln!("error: __complete requires a kind");
        return ErrorClass::InvalidInput.exit_code();
    };
    let prefix = args.get(1).map(String::as_str).unwrap_or("");
    match cli_discovery::completion_candidates(&repo_root, &state_dir, kind, prefix) {
        Ok(values) => {
            for value in values {
                println!("{value}");
            }
            0
        }
        Err(error) => {
            eprintln!("error: {error}");
            ErrorClass::InvalidInput.exit_code()
        }
    }
}

// ---------------------------------------------------------------------------
// Shared rendering helpers
// ---------------------------------------------------------------------------

fn render_json_or_human<F>(doc: &Json, format: OutputFormat, human: F)
where
    F: FnOnce(&Json) -> String,
{
    match format {
        OutputFormat::Human => print!("{}", human(doc)),
        OutputFormat::Json => println!("{}", json::encode(doc)),
        OutputFormat::Ndjson => println!("{}", json::encode(doc)),
    }
}

fn write_file_any(path: &str, text: &str) -> Result<(), String> {
    let path_ref = Path::new(path);
    if let Some(parent) = path_ref.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
    }
    fs::write(path_ref, text).map_err(|error| format!("cannot write {path}: {error}"))
}

// Keep RenderOptions referenced so future renderer-backed commands share the
// same defaults; the helper is intentionally public for tests.
#[allow(dead_code)]
fn default_render_options(format: OutputFormat) -> RenderOptions {
    RenderOptions::detect(format, false, false, None, false, false)
}

#[allow(dead_code)]
fn make_safe_renderer(opts: RenderOptions) -> SafeRenderer {
    SafeRenderer::new(make_renderer_with_writers(
        opts,
        Box::new(std::io::stdout()),
        Box::new(std::io::stderr()),
    ))
}

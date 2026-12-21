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
use std::sync::Mutex;
use std::time::Duration;

use tekmerion::tools::branch_explain;
use tekmerion::tools::cli_config::{self, ColorChoice, LoadedConfig, ProfileSettings};
use tekmerion::tools::cli_contract::{self, OutputControl};
use tekmerion::tools::cli_discovery;
use tekmerion::tools::cli_support;
use tekmerion::tools::coverage::{self, CoverageFilters};
use tekmerion::tools::diagnostics;
use tekmerion::tools::doctor;
use tekmerion::tools::evidence_intelligence;
use tekmerion::tools::execution_event::{
    now_unix_ms, parse_size, validate_run_id, RetentionPolicy, RunStore,
};
use tekmerion::tools::failure_explain;
use tekmerion::tools::flight_recorder;
use tekmerion::tools::flight_recorder::{TreeRenderOptions, TreeView};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::observability::{
    make_renderer_with_writers, ErrorClass, OutputFormat, Presentation, RenderOptions,
    SafeRenderer, StructuredError, Theme,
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
    presentation: Option<Presentation>,
    theme: Option<Theme>,
    tree: Option<TreeView>,
    tree_depth: Option<usize>,
    help: bool,
    version: bool,
    contract: OutputControl,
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
    theme: Theme,
    tree: TreeView,
    tree_depth: usize,
    state_dir: PathBuf,
    repo_root: PathBuf,
}

impl ResolvedCommon {
    fn tree_render_options(&self) -> TreeRenderOptions {
        let color = self.theme != Theme::Monochrome
            && self.color.unwrap_or(true)
            && proc::stdout_is_terminal()
            && !proc::ci_detected()
            && !proc::no_color_env();
        TreeRenderOptions::new(self.ascii)
            .with_view(self.tree)
            .with_max_depth(self.tree_depth)
            .with_theme(self.theme)
            .with_color(color)
    }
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
        if arg == "--json" {
            return OutputFormat::Json;
        }
        if arg == "--ndjson" {
            return OutputFormat::Ndjson;
        }
    }
    OutputFormat::Human
}

static ACTIVE_OUTPUT: Mutex<Option<(OutputControl, PathBuf)>> = Mutex::new(None);

fn error_format_hint(global: &GlobalArgs, args: &[String]) -> OutputFormat {
    if let Some(value) = &global.format {
        if let Some(format) = OutputFormat::parse(value) {
            return format;
        }
    }
    scraped_format(args)
}

fn emit_error(format: OutputFormat, error: &StructuredError) -> i32 {
    let active = ACTIVE_OUTPUT.lock().ok().and_then(|guard| guard.clone());
    let limit = active
        .as_ref()
        .and_then(|(control, _)| control.max_output_bytes);
    let state_dir = active
        .as_ref()
        .map(|(_, dir)| dir.clone())
        .unwrap_or_else(|| PathBuf::from(".bench/tekmerion-runs"));
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    match format {
        OutputFormat::Human => {
            let mut payload = format!("{}\n", error.render_human()).into_bytes();
            if let Some(limit) = limit {
                payload = cli_contract::bound_payload(
                    payload,
                    OutputFormat::Human,
                    Some(limit),
                    &state_dir,
                );
            }
            let _ = stderr.write_all(&payload);
            let _ = stderr.flush();
        }
        OutputFormat::Json | OutputFormat::Ndjson => {
            let mut payload = format!("{}\n", json::encode(&error.to_json())).into_bytes();
            if let Some(limit) = limit {
                payload = cli_contract::bound_payload(payload, format, Some(limit), &state_dir);
            }
            let _ = stdout.write_all(&payload);
            let _ = stdout.flush();
            let mut human = format!("{}\n", error.render_human()).into_bytes();
            if let Some(limit) = limit {
                human = cli_contract::bound_payload(
                    human,
                    OutputFormat::Human,
                    Some(limit),
                    &state_dir,
                );
            }
            let _ = stderr.write_all(&human);
            let _ = stderr.flush();
        }
    }
    error.class.exit_code()
}

fn parse_globals(raw: &[String]) -> Result<(GlobalArgs, Vec<String>), StructuredError> {
    let mut global = GlobalArgs::default();
    let mut rest = Vec::new();
    let mut index = 0;
    let mut alias_format: Option<OutputFormat> = None;
    let need = |raw: &[String], index: usize, flag: &str| -> Result<String, StructuredError> {
        raw.get(index).cloned().ok_or_else(|| {
            StructuredError::new(
                ErrorClass::InvalidInput,
                format!("option {flag} requires a value"),
            )
            .with_recovery(format!("see `tekmerion help` for {flag}"))
        })
    };
    let parse_u64 = |value: &str, flag: &str, min: u64| -> Result<u64, StructuredError> {
        match value.trim().parse::<u64>() {
            Ok(parsed) if parsed >= min => Ok(parsed),
            _ => Err(StructuredError::new(
                ErrorClass::InvalidInput,
                format!("invalid {flag} {value:?}; expected an integer >= {min}"),
            )
            .with_recovery(format!("pass {flag} with an integer >= {min}"))),
        }
    };
    let parse_tree_depth = |value: &str, flag: &str| -> Result<usize, StructuredError> {
        let parsed = parse_u64(value, flag, 1)?;
        if parsed > flight_recorder::MAX_TREE_DEPTH as u64 {
            return Err(StructuredError::new(
                ErrorClass::InvalidInput,
                format!(
                    "{flag} {parsed} is out of bounds; expected 1..={}",
                    flight_recorder::MAX_TREE_DEPTH
                ),
            )
            .with_recovery(format!(
                "pass {flag} with an integer between 1 and {}",
                flight_recorder::MAX_TREE_DEPTH
            )));
        }
        Ok(parsed as usize)
    };
    let mut set_alias = |format: OutputFormat| -> Result<(), StructuredError> {
        if let Some(existing) = alias_format {
            if existing != format {
                return Err(StructuredError::new(
                    ErrorClass::InvalidInput,
                    "conflicting output format aliases: --json and --ndjson cannot be combined",
                )
                .with_recovery("choose one of --json, --ndjson or --format human|json|ndjson"));
            }
        }
        alias_format = Some(format);
        Ok(())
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
            "--json" => {
                set_alias(OutputFormat::Json)?;
                index += 1;
            }
            "--ndjson" => {
                set_alias(OutputFormat::Ndjson)?;
                index += 1;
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
            "--theme" => {
                let value = need(raw, index + 1, arg)?;
                let parsed = Theme::parse(&value).ok_or_else(|| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!(
                            "unknown --theme {value:?}; expected default|monochrome|high-contrast"
                        ),
                    )
                    .with_recovery("pass --theme default, monochrome or high-contrast")
                })?;
                if let Some(existing) = global.theme {
                    if existing != parsed {
                        return Err(StructuredError::new(
                            ErrorClass::InvalidInput,
                            format!(
                                "conflicting --theme values: {} and {}",
                                existing.as_str(),
                                parsed.as_str()
                            ),
                        )
                        .with_recovery("pass one consistent --theme value"));
                    }
                }
                global.theme = Some(parsed);
                index += 2;
            }
            other if other.starts_with("--theme=") => {
                let value = other.trim_start_matches("--theme=");
                let parsed = Theme::parse(value).ok_or_else(|| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!(
                            "unknown --theme {value:?}; expected default|monochrome|high-contrast"
                        ),
                    )
                    .with_recovery("pass --theme default, monochrome or high-contrast")
                })?;
                if let Some(existing) = global.theme {
                    if existing != parsed {
                        return Err(StructuredError::new(
                            ErrorClass::InvalidInput,
                            format!(
                                "conflicting --theme values: {} and {}",
                                existing.as_str(),
                                parsed.as_str()
                            ),
                        )
                        .with_recovery("pass one consistent --theme value"));
                    }
                }
                global.theme = Some(parsed);
                index += 1;
            }
            "--tree" => {
                let value = need(raw, index + 1, arg)?;
                let parsed = TreeView::parse(&value).ok_or_else(|| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("unknown --tree {value:?}; expected expanded|compact|collapsed"),
                    )
                    .with_recovery("pass --tree expanded, compact or collapsed")
                })?;
                global.tree = Some(parsed);
                index += 2;
            }
            other if other.starts_with("--tree=") => {
                let value = other.trim_start_matches("--tree=");
                let parsed = TreeView::parse(value).ok_or_else(|| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("unknown --tree {value:?}; expected expanded|compact|collapsed"),
                    )
                    .with_recovery("pass --tree expanded, compact or collapsed")
                })?;
                global.tree = Some(parsed);
                index += 1;
            }
            "--tree-depth" | "--tree-expand" => {
                let value = need(raw, index + 1, arg)?;
                let parsed = parse_tree_depth(&value, arg)?;
                global.tree_depth = Some(parsed);
                index += 2;
            }
            other if other.starts_with("--tree-depth=") => {
                let value = other.trim_start_matches("--tree-depth=");
                let parsed = parse_tree_depth(value, "--tree-depth")?;
                global.tree_depth = Some(parsed);
                index += 1;
            }
            other if other.starts_with("--tree-expand=") => {
                let value = other.trim_start_matches("--tree-expand=");
                let parsed = parse_tree_depth(value, "--tree-expand")?;
                global.tree_depth = Some(parsed);
                index += 1;
            }
            "--presentation" => {
                let value = need(raw, index + 1, arg)?;
                let parsed = Presentation::parse(&value).ok_or_else(|| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!(
                            "unknown --presentation {value:?}; expected compact|detailed|interactive"
                        ),
                    )
                    .with_recovery("pass --presentation compact, detailed or interactive")
                })?;
                if let Some(existing) = global.presentation {
                    if existing != parsed {
                        return Err(StructuredError::new(
                            ErrorClass::InvalidInput,
                            format!(
                                "conflicting --presentation values: {} and {}",
                                existing.as_str(),
                                parsed.as_str()
                            ),
                        )
                        .with_recovery("pass one consistent --presentation level"));
                    }
                }
                global.presentation = Some(parsed);
                index += 2;
            }
            "--non-interactive" => {
                global.contract.non_interactive = true;
                index += 1;
            }
            "--offline" => {
                global.contract.offline = true;
                index += 1;
            }
            "--reproducible" => {
                global.contract.reproducible = true;
                index += 1;
            }
            "--summary" => {
                global.contract.summary = true;
                index += 1;
            }
            "--artifact-ref" => {
                global.contract.artifact_ref = true;
                index += 1;
            }
            "--explain" => {
                global.contract.explain = true;
                index += 1;
            }
            "--fields" => {
                let value = need(raw, index + 1, arg)?;
                let fields: Vec<String> = value
                    .split(',')
                    .map(|field| field.trim().to_string())
                    .collect();
                if fields.is_empty() || fields.iter().any(|field| field.is_empty()) {
                    return Err(StructuredError::new(
                        ErrorClass::InvalidInput,
                        "--fields requires a non-empty comma-separated list of field names",
                    )
                    .with_recovery("example: --fields verdict,outcome_class,evidence"));
                }
                global.contract.fields = Some(fields);
                index += 2;
            }
            "--detail" => {
                let value = need(raw, index + 1, arg)?;
                match value.trim().to_ascii_lowercase().as_str() {
                    "compact" | "default" => global.contract.detail_full = false,
                    "full" => global.contract.detail_full = true,
                    _ => {
                        return Err(StructuredError::new(
                            ErrorClass::InvalidInput,
                            format!("unknown --detail {value:?}; expected compact|full"),
                        )
                        .with_recovery("pass --detail compact or --detail full"));
                    }
                }
                index += 2;
            }
            "--max-output-bytes" => {
                let value = need(raw, index + 1, arg)?;
                let parsed = parse_u64(&value, "--max-output-bytes", 256)?;
                global.contract.max_output_bytes = Some(parsed as usize);
                index += 2;
            }
            "--limit" => {
                let value = need(raw, index + 1, arg)?;
                let parsed = parse_u64(&value, "--limit", 1)?;
                global.contract.limit = Some(parsed as usize);
                index += 2;
            }
            "--cursor" => {
                let value = need(raw, index + 1, arg)?;
                if value.trim().is_empty() {
                    return Err(StructuredError::new(
                        ErrorClass::InvalidInput,
                        "--cursor requires a non-empty token",
                    ));
                }
                global.contract.cursor = Some(value);
                index += 2;
            }
            "--since" => {
                let value = need(raw, index + 1, arg)?;
                if value.trim().is_empty() {
                    return Err(StructuredError::new(
                        ErrorClass::InvalidInput,
                        "--since requires a sequence number or time value",
                    ));
                }
                global.contract.since = Some(value);
                index += 2;
            }
            "--output" => {
                let value = need(raw, index + 1, arg)?;
                if value.trim().is_empty() {
                    return Err(StructuredError::new(
                        ErrorClass::InvalidInput,
                        "--output requires a path",
                    ));
                }
                global.contract.output = Some(value);
                index += 2;
            }
            "--jobs" => {
                let value = need(raw, index + 1, arg)?;
                let parsed = parse_u64(&value, "--jobs", 1)?;
                global.contract.jobs = Some(parsed);
                index += 2;
            }
            "--max-attempts" => {
                let value = need(raw, index + 1, arg)?;
                let parsed = parse_u64(&value, "--max-attempts", 1)?;
                global.contract.max_attempts = Some(parsed);
                index += 2;
            }
            other if other.starts_with("--presentation=") => {
                let value = other.trim_start_matches("--presentation=");
                let parsed = Presentation::parse(value).ok_or_else(|| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!(
                            "unknown --presentation {value:?}; expected compact|detailed|interactive"
                        ),
                    )
                    .with_recovery("pass --presentation compact, detailed or interactive")
                })?;
                if let Some(existing) = global.presentation {
                    if existing != parsed {
                        return Err(StructuredError::new(
                            ErrorClass::InvalidInput,
                            format!(
                                "conflicting --presentation values: {} and {}",
                                existing.as_str(),
                                parsed.as_str()
                            ),
                        )
                        .with_recovery("pass one consistent --presentation level"));
                    }
                }
                global.presentation = Some(parsed);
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
    if let Some(alias) = alias_format {
        if let Some(explicit) = &global.format {
            if OutputFormat::parse(explicit) != Some(alias) {
                return Err(StructuredError::new(
                    ErrorClass::InvalidInput,
                    format!(
                        "conflicting output format: --format {explicit:?} disagrees with the {} alias",
                        alias.as_str()
                    ),
                )
                .with_recovery("use one consistent format: --format human|json|ndjson, --json or --ndjson"));
            }
        } else {
            global.format = Some(alias.as_str().to_string());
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
    let mut color_override = color_choice.and_then(ColorChoice::override_bool);
    let mut ascii = global.ascii || settings.ascii.unwrap_or(false);
    let mut reduced_motion = global.reduced_motion || settings.reduced_motion.unwrap_or(false);
    let theme = match global.theme {
        Some(theme) => theme,
        None => match Theme::from_env() {
            Ok(Some(theme)) => theme,
            Ok(None) => Theme::Default,
            Err(message) => {
                return Err(
                    StructuredError::new(ErrorClass::InvalidInput, message).with_recovery(
                        "set TEKMERION_THEME to default|monochrome|high-contrast or pass --theme",
                    ),
                )
            }
        },
    };
    let tree = global.tree.unwrap_or(TreeView::Expanded);
    let tree_depth = global.tree_depth.unwrap_or(flight_recorder::MAX_TREE_DEPTH);
    if global.contract.reproducible {
        ascii = true;
        reduced_motion = true;
        color_override = Some(false);
    } else if global.contract.non_interactive {
        reduced_motion = true;
    }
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
        verbose: global.verbose || settings.verbose.unwrap_or(false) || global.contract.detail_full,
        quiet: global.quiet || settings.quiet.unwrap_or(false),
        color: color_override,
        ascii,
        reduced_motion,
        theme,
        tree,
        tree_depth,
        state_dir,
        repo_root,
        settings,
    })
}

fn run(raw: Vec<String>) -> i32 {
    let format_hint = scraped_format(&raw);
    let (mut global, rest) = match parse_globals(&raw) {
        Ok(parsed) => parsed,
        Err(error) => return emit_error(format_hint, &error),
    };
    let active_state_dir = global
        .state_dir
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| RunStore::resolve(None));
    if let Ok(mut guard) = ACTIVE_OUTPUT.lock() {
        *guard = Some((global.contract.clone(), active_state_dir));
    }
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
        let format_guess = global
            .format
            .as_deref()
            .and_then(OutputFormat::parse)
            .unwrap_or(format_hint);
        if let Err(error) =
            cli_contract::validate_contract_command("help", &global.contract, format_guess)
        {
            return emit_error(format_guess, &error);
        }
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
    let mut command_args = command_args;
    if command != "schema" {
        while let Some(pos) = command_args.iter().position(|arg| arg == "--schema") {
            if let Some(next) = command_args.get(pos + 1) {
                if !next.starts_with('-') {
                    return emit_error(
                        format_hint,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            format!(
                                "--schema for `{command}` is a flag that takes no value; {next:?} was supplied"
                            ),
                        )
                        .with_recovery(format!(
                            "use `tekmerion schema {next}` to show a schema document, or `tekmerion {command} --schema` to print the applicable output schema reference"
                        )),
                    );
                }
            }
            global.contract.schema_only = true;
            command_args.remove(pos);
        }
    }
    let format_guess = global
        .format
        .as_deref()
        .and_then(OutputFormat::parse)
        .unwrap_or(format_hint);
    if let Err(error) =
        cli_contract::validate_contract_command(&command, &global.contract, format_guess)
    {
        return emit_error(format_guess, &error);
    }
    if global.contract.schema_only {
        return emit_schema_reference(&global, &command);
    }
    if global.contract.reproducible {
        std::env::set_var("LC_ALL", "C");
        std::env::set_var("LANG", "C");
        std::env::set_var("TZ", "UTC");
        std::env::set_var("TEKMERION_ASCII", "1");
        std::env::set_var("TEKMERION_REDUCED_MOTION", "1");
        std::env::set_var("NO_COLOR", "1");
        if command == "doctor" {
            return emit_error(
                format_guess,
                &StructuredError::new(
                    ErrorClass::Unsupported,
                    "--reproducible is not supported for `doctor`: its response includes the wall-clock generated_unix_ms field required by tekmerion.doctor/1",
                )
                .with_recovery("run doctor without --reproducible; reproducible controls are applied to deterministic responses")
                .with_detail(Json::object([(
                    "reason_code",
                    Json::Str("unsupported-flag-for-command".to_string()),
                )])),
            );
        }
        if let Some(flag) = command_args.iter().find(|arg| {
            matches!(
                arg.as_str(),
                "--watch" | "--detach" | "--notify" | "--pause-after"
            )
        }) {
            return emit_error(
                format_guess,
                &StructuredError::new(
                    ErrorClass::Unsupported,
                    format!("--reproducible cannot be combined with {flag}: continuous, detached, notification or paused execution is not deterministic"),
                )
                .with_recovery(format!("remove --reproducible or {flag}"))
                .with_detail(Json::object([(
                    "reason_code",
                    Json::Str("unsupported-flag-combination".to_string()),
                )])),
            );
        }
    }
    if global.contract.non_interactive && command_args.iter().any(|arg| arg == "--watch") {
        return emit_error(
            format_guess,
            &StructuredError::new(
                ErrorClass::Unsupported,
                "--non-interactive cannot be combined with --watch: a continuous watch loop is an interactive/streaming mode",
            )
            .with_recovery("remove --watch or --non-interactive; use --watch-iterations for bounded runs")
            .with_detail(Json::object([(
                "reason_code",
                Json::Str("unsupported-flag-combination".to_string()),
            )])),
        );
    }
    if global.presentation.is_some() && !matches!(command.as_str(), "verify" | "check") {
        return emit_error(
            format_guess,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                format!(
                    "--presentation is only supported for `verify` and `check`; `{command}` emits a structured document without presentation levels"
                ),
            )
            .with_recovery("remove --presentation or use `verify`/`check`"),
        );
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
        "impact" => cmd_impact(&global, &command_args),
        "evidence" => cmd_evidence(&global, &command_args),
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
                println!("usage: tekmerion runs <list|inspect <run-id>|status <run-id|latest>|wait <run-id|latest> --timeout <ms|s>|events <run-id|latest> [--since <seq|elapsed>]|explain <run-id|latest>|resume <run-id>|replay <run-id>|compare <a> <b>|stop <run-id>> [options]\n");
                println!("The run journal lives under the state dir (default .bench/tekmerion-runs, override with --state-dir or TEKMERION_STATE_DIR).");
                println!("  list [--format human|json|ndjson] [--limit <N>] [--cursor <token>] [--since <unix-ms>] [--summary] [--fields <a,b>] [--artifact-ref]");
                println!("  inspect <run-id|latest|previous> [--events] [--replay] [--critical-path] [--html <path>]");
                println!("  status <run-id|latest|previous> [--critical-path]   (current durable status from meta/journal/result)");
                println!("  wait <run-id|latest|previous> --timeout <ms|s> [--critical-path]   (bounded polling; structured timeout/interrupted outcome)");
                println!("  events <run-id|latest|previous> [--since <seq|nms|ns>] [--limit <N>] [--cursor <token>]");
                println!("  explain <run-id|latest|previous> [--critical-path]   (why the run reached its outcome; phase timeline/obstructions/resources/verdict)");
                println!("  resume <run-id>  (reuses the run only when spec/input digests match; otherwise restarts safely)");
                println!("  replay <run-id>  (deterministic reconstruction from recorded events)");
                println!("  compare <a> <b>  (compare two runs: verdict, reason, target, digests, event counts)");
                println!("  stop <run-id>    (SIGTERM to the recorded process group/pid for detached runs)");
                println!("  prune [--retain <N>] [--max-bytes <bytes|K|M|G>] [--dry-run]  (bounded retention; active/latest/reuse-source runs are never pruned)");
                println!(
                    "run ids may be abbreviated to a unique prefix (e.g. `runs inspect run-123`)."
                );
            }
            "explain" => {
                println!(
                    "usage: tekmerion explain <obstruction-id> [--dependencies] [--branch-dump <path>] [--format human|json|ndjson]\n"
                );
                println!("Reads committed research/failures records natively (content-address checked) and emits a compact");
                println!("tekmerion.obstruction-explanation/1 with classification, location, constraints, affected obligations/tasks,");
                println!("honest unknown fields, counterexample status, preserved-evidence status, recovery strategies and");
                println!("a five-question diagnostic. --dependencies adds committed dependency/capability links labelled");
                println!("established vs predicted. Prefix ids are accepted; unknown/ambiguous ids fail closed.");
                println!("--branch-dump <path> reads a committed branch dump natively and adds structural residual bitval/carry-chain");
                println!("classification plus exact carry-column left-nullspace and row-combination verification (diagnostic only).");
                println!("examples: tekmerion explain 0180002735f9 --format json");
                println!("          tekmerion explain b893cbf384f --dependencies --json");
                println!("          tekmerion explain --branch-dump research/receipts/t11_126_11-measurements/run11_dump.txt --format json");
            }
            "capabilities" => {
                println!("usage: tekmerion capabilities [--format json|human]\n");
                println!("Lists commands, flags, schemas, error classes, exit codes and trust boundary (native Rust; no Python).");
            }
            "coverage" => {
                println!("usage: tekmerion coverage [filters] [--format human|json|ndjson] [--watch] [--html <path>]\n");
                println!("Reads the real committed coverage ledger (279/898 official_accepted) and capability leverage/portfolio.");
                println!("filters: --arch --family --op --status --solver --provenance --construction --search");
                println!("options: --rows --no-leverage --deps <capability> --group-by obstruction|arithmetic-family --opportunities --html <path> --watch --watch-interval-ms <ms> --watch-iterations <n>");
                println!("grouping: arithmetic-family maps coverage.csv op via documented VERBS to families.csv metadata; obstruction uses committed failure/refusal classifications only and reports (ungrouped) with a reason otherwise.");
                println!("opportunities: deterministic ranked frontier leverage view with real counts; opportunities may overlap and do not guarantee proof closure.");
                println!("output: --json --ndjson --schema --summary --fields <a,b> --detail <compact|full> --max-output-bytes <N> --output <path> --limit <N> --cursor <token> --artifact-ref --non-interactive --offline --reproducible");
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
                    "options: --kind <...> --events --replay --format human|json|ndjson --json --ndjson --schema --summary --fields <a,b> --detail <compact|full> --max-output-bytes <N> --output <path> --since <seq|time> --artifact-ref --non-interactive --offline --reproducible"
                );
                println!(
                    "unsupported target kinds are refused with error class unsupported (exit 5)."
                );
            }
            "status" => {
                println!("usage: tekmerion status [--format human|json] [--json] [--state-dir <dir>] [--repo <dir>] [--summary] [--fields <a,b>] [--artifact-ref] [--detail full] [--max-output-bytes <N>] [--output <path>]\n");
                println!("Read-only summary: doctor environment checks, local run state, verification verdict history and committed coverage status.");
                println!(
                    "Unreadable/unavailable fields are reported explicitly instead of fabricated."
                );
            }
            "search" => {
                println!(
                    "usage: tekmerion search <query> [--limit N] [--format human|json] [--json]\n"
                );
                println!("Pagination: --limit <N> --cursor <token> (stable deterministic cursor bound to query context); --summary, --fields <a,b>, --artifact-ref, --max-output-bytes <N>, --output <path>.");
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
                    "usage: tekmerion diff --against <ref> [options] | tekmerion diff <run-id-a> <run-id-b> [options]\n"
                );
                println!("`--against <ref>` performs a real read-only comparison of workspace evidence/certificate state against the resolved git commit (git plumbing, --no-optional-locks).");
                println!("Reports unaffected certificates/evidence, invalidated certificates/evidence, recheck-required items, new coverage obligations,");
                println!("certificate-size regressions, recorded memory regressions, proof/construction changes, dependency changes, newly introduced assumptions,");
                println!("and an estimated re-verification range only when derived from real local profile history (otherwise explicit unavailable).");
                println!("Non-git directories fail closed (refused, exit 5); unknown refs fail closed (not-found, exit 3).");
                println!("With two run ids the command remains an exact alias of `runs compare` (schema tekmerion.run-compare/1).");
                println!("options: --against <ref> --format human|json --summary --fields <a,b> --max-output-bytes <N> --artifact-ref --repo <dir>");
            }
            "impact" => {
                println!("usage: tekmerion impact <artifact> [--format human|json] [--json]\n");
                println!("Read-only impact/counterfactual query for a capability, lemma, assumption, evidence bundle/certificate or claim.");
                println!("Answers dependents, invalid-if-changed, obstructions affecting unsupported routines, additional relationships that may help,");
                println!("reusable evidence and recheck-required items, separating established committed facts from predicted consequences.");
                println!("Unknown/unavailable data is explicit; coverage task ids are refused (exit 4) — use `tekmerion deps <task>` instead.");
                println!("options: --format human|json --summary --fields <a,b> --max-output-bytes <N> --artifact-ref --repo <dir>");
            }
            "evidence" => {
                println!("usage: tekmerion evidence <inspect|export> <certificate-id-or-path> [options]\n");
                println!("Portable evidence inspection/export for native certificates, claims and evidence bundles.");
                println!("Reports verification requirements, assumptions (or explicit unknown), provenance, dependencies, integrity/digests, schema/version,");
                println!("offline recheck availability and the payload or a stable content-addressed reference. Never manufactures a verdict.");
                println!("options: --format human|json --summary --fields <a,b> --max-output-bytes <N> --output <path> --artifact-ref --repo <dir>");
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
    println!("                --theme default|monochrome|high-contrast (precedence: --theme > TEKMERION_THEME > default; presentation-only)");
    println!("                --tree expanded|compact|collapsed --tree-depth <1..8> (human critical-path tree; default expanded/depth 8;\n                 collapsed summaries state exact hidden counts and keep active/blocking/error nodes visible or named)");
    println!("                --presentation compact|detailed|interactive (verify/check; compact default; interactive degrades off-TTY/CI/reduced-motion)");
    println!("                --help/-h --version/-V");
    println!("ai-native output: --json --ndjson --schema --summary --fields <a,b> --detail <compact|full>");
    println!("                  --max-output-bytes <N> --output <path> --limit <N> --cursor <token> --since <seq|time>");
    println!("                  --artifact-ref --explain --non-interactive --offline --reproducible --jobs <1> --max-attempts <1>");
    println!("outcome classes: VERIFIED REUSED(no checker this run; reused_from set; refused at gates) CONDITIONAL(reserved,producible=false)");
    println!("                 DISPROVED INCONCLUSIVE UNSUPPORTED RESOURCE_EXHAUSTED INTERRUPTED INVALID_EVIDENCE INVALID_INPUT INTERNAL_ERROR");
    println!("                 (taxonomy: tekmerion.outcome-taxonomy/1; structured errors carry outcome_class/retry_permitted/next_actions)");
    println!("diagnostic codes: stable TKM-Exxxx / TKM-Oxxxx; errors, explain output and completion reports answer");
    println!("                 what happened, where, why, what remains valid and what to do next");
    println!("                 (table: tekmerion.diagnostic-codes/1; see `tekmerion capabilities --json`)");
    println!("support matrix:  run `tekmerion help --json` or `tekmerion capabilities --json` (ai_contract.support_matrix)");
    println!("environment:    NO_COLOR, CI, COLUMNS, TEKMERION_STATE_DIR, TEKMERION_CONFIG, TEKMERION_PROFILE, TEKMERION_ASCII,");
    println!("                TEKMERION_THEME, TEKMERION_REDUCED_MOTION, TEKMERION_TEST_PHASE_DELAY_MS (test fault injection)");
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
    "--theme",
    "--tree",
    "--tree-depth",
    "--tree-expand",
    "--presentation",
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
    let detail = Json::object([
        ("reason_code", Json::Str("unknown-option".to_string())),
        ("flag", Json::Str(option.to_string())),
        ("command", Json::Str(command.to_string())),
        ("phase", Json::Str("argument-parsing".to_string())),
    ]);
    let help_command = if command.contains(' ') {
        "tekmerion help".to_string()
    } else {
        format!("tekmerion help {command}")
    };
    error = error
        .with_detail(detail)
        .with_recovery_command(help_command);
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
        Err(error) => return emit_error(error_format_hint(global, args), &error),
    };
    let format = common.format;
    if let Err(error) = cli_contract::validate_contract_command("verify", &global.contract, format)
    {
        return emit_error(format, &error);
    }
    if let Err(error) =
        cli_contract::validate_since_value("verify", global.contract.since.as_deref())
    {
        return emit_error(format, &error);
    }
    if global.contract.since.is_some() && format != OutputFormat::Ndjson {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "--since filters the NDJSON execution-event stream and requires --ndjson/--format ndjson",
            )
            .with_recovery("use --ndjson with --since, or remove --since")
            .with_detail(Json::object([(
                "reason_code",
                Json::Str("since-requires-ndjson".to_string()),
            )])),
        );
    }
    if let Err(error) = cli_contract::validate_verify_fields(&global.contract) {
        return emit_error(format, &error);
    }
    if let Some(presentation) = global.presentation {
        match presentation {
            Presentation::Interactive => {
                if format != OutputFormat::Human {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "--presentation interactive requires --format human; JSON/NDJSON carry the same events and report without animation",
                        )
                        .with_recovery("use --presentation compact|detailed with --json/--ndjson, or --format human for interactive"),
                    );
                }
                if global.contract.summary || global.contract.fields.is_some() {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "--presentation interactive cannot be combined with --summary/--fields: those select a bounded structured document with no animation",
                        )
                        .with_recovery("remove --presentation interactive or --summary/--fields"),
                    );
                }
            }
            Presentation::Compact => {
                if global.verbose || global.contract.detail_full {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "--presentation compact conflicts with --verbose/--detail full",
                        )
                        .with_recovery("use --presentation detailed, --verbose or --detail full for expanded output"),
                    );
                }
            }
            Presentation::Detailed => {}
        }
    }
    let known_flags = [
        "--kind",
        "--memory-limit",
        "--cpu-limit",
        "--timeout",
        "--dry-run",
        "--plan",
        "--cache-explain",
        "--pause-after",
        "--stall-ms",
        "--notify",
        "--detach",
        "--run-id",
        "--recompute",
        "--force",
    ];
    let mut kind: Option<String> = None;
    let mut timeout_ms: Option<u64> = common.settings.timeout_ms;
    let mut memory_limit_bytes: Option<u64> = common.settings.memory_limit_bytes;
    let mut cpu_limit_ms: Option<u64> = None;
    let mut stall_ms: Option<u64> = common.settings.stall_ms;
    let mut notify: bool = common.settings.notify.unwrap_or(false);
    let mut dry_run = false;
    let mut plan = false;
    let mut cache_explain = false;
    let mut detach = false;
    let mut recompute = false;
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
            "--plan" => {
                plan = true;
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
            "--recompute" | "--force" => {
                recompute = true;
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
    if plan {
        if let Some(flag) = [
            (detach, "--detach"),
            (pause_after.is_some(), "--pause-after"),
            (notify, "--notify"),
        ]
        .into_iter()
        .find_map(|(present, flag)| present.then_some(flag))
        {
            return contract_refusal(
                format,
                "verify",
                flag,
                "--plan is a read-only pre-execution plan and cannot start a detached, paused or notifying run",
                "remove --plan or remove the execution-control flag",
            );
        }
    }
    let injected_delay_ms = std::env::var("TEKMERION_TEST_PHASE_DELAY_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok());
    let mut opts = VerifyOptions {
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
        plan,
        cache_explain,
        detach,
        notify,
        stall_ms,
        injected_delay_ms,
        run_id_override: run_id,
        resume_run: None,
        recompute,
        presentation: global.presentation,
        theme: common.theme,
        contract: global.contract.clone(),
    };
    if (plan || dry_run) && !opts.contract.artifact_ref {
        opts.contract.suppress_artifact_writes = true;
    }
    if detach {
        return spawn_detached(&opts, &target, format);
    }
    verify::verify_cli(opts, &target)
}

fn spawn_detached(opts: &VerifyOptions, target: &str, format: OutputFormat) -> i32 {
    if !proc::process_control_supported() {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::Unsupported,
                "detached execution requires Unix process-group control and is unsupported on this platform"
                    .to_string(),
            )
            .with_recovery("run `tekmerion verify` in the foreground without --detach"),
        );
    }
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
    if opts.recompute {
        command.arg("--recompute");
    }
    let log_stdout = match log_file.try_clone() {
        Ok(clone) => clone,
        Err(error) => {
            return emit_error(
                format,
                &StructuredError::new(
                    ErrorClass::Internal,
                    format!(
                        "cannot duplicate detach log {}: {error}",
                        log_path.display()
                    ),
                ),
            )
        }
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_stdout))
        .stderr(Stdio::from(log_file));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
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
        Err(error) => return emit_error(error_format_hint(global, args), &error),
    };
    let format = common.format;
    let Some(sub) = args.first().map(String::as_str) else {
        return emit_error(
            format,
            &StructuredError::new(ErrorClass::InvalidInput, "runs requires a subcommand")
                .with_recovery("usage: tekmerion runs list|inspect|status|wait|events|explain|resume|replay|compare|stop [run-id|latest|previous] [options]"),
        );
    };
    if sub == "inspect" {
        if let Some(value) = global.contract.since.as_deref() {
            if let Err(error) = flight_recorder::parse_run_event_since(value) {
                return emit_error(format, &error);
            }
        }
    } else if !matches!(sub, "events" | "status" | "explain" | "wait") {
        if let Err(error) =
            cli_contract::validate_since_value("runs", global.contract.since.as_deref())
        {
            return emit_error(format, &error);
        }
    }
    let store = RunStore::new(&common.state_dir);
    match sub {
        "prune" => {
            let mut retain: Option<usize> = None;
            let mut max_bytes: Option<u64> = None;
            let mut dry_run = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--retain" => match args.get(index + 1) {
                        Some(value) => match value.trim().parse::<usize>() {
                            Ok(parsed) if parsed > 0 => {
                                retain = Some(parsed);
                                index += 2;
                            }
                            _ => {
                                return emit_error(
                                    format,
                                    &StructuredError::new(
                                        ErrorClass::InvalidInput,
                                        format!("--retain {value:?} must be a positive integer"),
                                    ),
                                )
                            }
                        },
                        None => {
                            return emit_error(
                                format,
                                &StructuredError::new(
                                    ErrorClass::InvalidInput,
                                    "--retain requires a positive integer",
                                ),
                            )
                        }
                    },
                    "--max-bytes" => match args.get(index + 1) {
                        Some(value) => match parse_size(value) {
                            Some(parsed) if parsed > 0 => {
                                max_bytes = Some(parsed);
                                index += 2;
                            }
                            _ => {
                                return emit_error(
                                    format,
                                    &StructuredError::new(
                                        ErrorClass::InvalidInput,
                                        format!("--max-bytes {value:?} must be a positive byte size (bytes or K/M/G suffix)"),
                                    ),
                                )
                            }
                        },
                        None => {
                            return emit_error(
                                format,
                                &StructuredError::new(
                                    ErrorClass::InvalidInput,
                                    "--max-bytes requires a byte size",
                                ),
                            )
                        }
                    },
                    "--dry-run" => {
                        dry_run = true;
                        index += 1;
                    }
                    other if other.starts_with('-') => {
                        return unknown_option(
                            "runs prune",
                            other,
                            format,
                            &["--retain <N>", "--max-bytes <bytes|K|M|G>", "--dry-run", "--format"],
                        );
                    }
                    other => {
                        return emit_error(
                            format,
                            &StructuredError::new(
                                ErrorClass::InvalidInput,
                                format!("runs prune takes no positional argument (got {other:?})"),
                            ),
                        )
                    }
                }
            }
            if global.contract.limit.is_some()
                || global.contract.cursor.is_some()
                || global.contract.since.is_some()
            {
                return contract_refusal(
                    format,
                    "runs prune",
                    "--limit/--cursor/--since",
                    "prune applies bounded retention and returns one report document",
                    "remove --limit/--cursor/--since",
                );
            }
            let policy = RetentionPolicy::resolve(retain, max_bytes);
            match store.prune(&policy, dry_run) {
                Ok(result) => {
                    let doc = result.to_json();
                    output_doc(
                        global,
                        "runs",
                        &doc,
                        format,
                        &common.state_dir,
                        common.quiet,
                        render_prune_human,
                    )
                }
                Err(message) => {
                    emit_error(format, &StructuredError::new(ErrorClass::Internal, message))
                }
            }
        }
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
                Ok(mut doc) => {
                    if let Some(since) = global.contract.since.as_deref() {
                        match cli_contract::parse_since_for("runs", since) {
                            Ok(filter) => doc = cli_contract::filter_runs_doc(&doc, filter),
                            Err(error) => return emit_error(format, &error),
                        }
                    }
                    let context = cli_contract::pagination_context(
                        "runs list",
                        &[common.state_dir.to_string_lossy().as_ref()],
                    );
                    let default_limit =
                        if global.contract.limit.is_some() || global.contract.cursor.is_some() {
                            Some(50)
                        } else {
                            None
                        };
                    match cli_contract::paginate_doc(
                        &doc,
                        "runs",
                        default_limit,
                        &context,
                        &global.contract,
                    ) {
                        Ok(paginated) => doc = paginated,
                        Err(error) => return emit_error(format, &error),
                    }
                    match format {
                        OutputFormat::Ndjson => {
                            match cli_contract::emit_ndjson_rows(
                                "runs",
                                &doc,
                                "runs",
                                &global.contract,
                                &common.state_dir,
                            ) {
                                Ok(()) => 0,
                                Err(error) => emit_error(format, &error),
                            }
                        }
                        _ => output_doc(
                            global,
                            "runs",
                            &doc,
                            format,
                            &common.state_dir,
                            common.quiet,
                            verify::render_runs_human,
                        ),
                    }
                }
                Err(error) => emit_error(format, &error),
            }
        }
        "status" => {
            let mut selector: Option<String> = None;
            let mut critical_path = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--critical-path" => {
                        critical_path = true;
                        index += 1;
                    }
                    other if other.starts_with('-') => {
                        return unknown_option(
                            "runs status",
                            other,
                            format,
                            &["--critical-path", "--format"],
                        );
                    }
                    other => {
                        if selector.replace(other.to_string()).is_some() {
                            return emit_error(
                                format,
                                &StructuredError::new(
                                    ErrorClass::InvalidInput,
                                    "runs status accepts one run id or latest/previous",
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
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        "runs status requires a run id",
                    )
                    .with_recovery(
                        "usage: tekmerion runs status <run-id|latest|previous> [--critical-path]",
                    ),
                );
            };
            if global.contract.limit.is_some() || global.contract.cursor.is_some() {
                return contract_refusal(
                    format,
                    "runs status",
                    "--limit/--cursor",
                    "status returns one current-state document, not a paginated collection",
                    "remove --limit/--cursor or use `runs events`/`runs list`",
                );
            }
            let since = match global.contract.since.as_deref() {
                Some(value) => match flight_recorder::parse_run_event_since(value) {
                    Ok(filter) => Some(filter),
                    Err(error) => return emit_error(format, &error),
                },
                None => None,
            };
            match flight_recorder::run_status_json(
                &store,
                &selector,
                &common.repo_root,
                critical_path,
                since,
            ) {
                Ok(doc) => {
                    let tree_opts = common.tree_render_options();
                    output_doc(
                        global,
                        "runs",
                        &doc,
                        format,
                        &common.state_dir,
                        common.quiet,
                        |doc| flight_recorder::render_status_human_opts_with(doc, &tree_opts),
                    )
                }
                Err(error) => emit_error(format, &error),
            }
        }
        "events" => {
            let mut selector: Option<String> = None;
            for arg in args.iter().skip(1) {
                if arg.starts_with('-') {
                    return unknown_option("runs events", arg, format, &["--format"]);
                }
                if selector.replace(arg.clone()).is_some() {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "runs events accepts one run id or latest/previous",
                        ),
                    );
                }
            }
            let Some(selector) = selector else {
                return emit_error(
                    format,
                    &StructuredError::new(ErrorClass::InvalidInput, "runs events requires a run id")
                        .with_recovery("usage: tekmerion runs events <run-id|latest|previous> [--since <seq|elapsed>]"),
                );
            };
            let since = match global.contract.since.as_deref() {
                Some(value) => match flight_recorder::parse_run_event_since(value) {
                    Ok(filter) => Some(filter),
                    Err(error) => return emit_error(format, &error),
                },
                None => None,
            };
            match flight_recorder::run_events_json(&store, &selector, since) {
                Ok(mut doc) => {
                    let since_text = global
                        .contract
                        .since
                        .clone()
                        .unwrap_or_else(|| "all".to_string());
                    let context = cli_contract::pagination_context(
                        "runs events",
                        &[selector.as_str(), since_text.as_str()],
                    );
                    let default_limit =
                        if global.contract.limit.is_some() || global.contract.cursor.is_some() {
                            Some(50)
                        } else {
                            None
                        };
                    match cli_contract::paginate_doc(
                        &doc,
                        "events",
                        default_limit,
                        &context,
                        &global.contract,
                    ) {
                        Ok(paginated) => doc = paginated,
                        Err(error) => return emit_error(format, &error),
                    }
                    match format {
                        OutputFormat::Ndjson => {
                            match cli_contract::emit_ndjson_rows(
                                "runs",
                                &doc,
                                "events",
                                &global.contract,
                                &common.state_dir,
                            ) {
                                Ok(()) => 0,
                                Err(error) => emit_error(format, &error),
                            }
                        }
                        _ => output_doc(
                            global,
                            "runs",
                            &doc,
                            format,
                            &common.state_dir,
                            common.quiet,
                            flight_recorder::render_events_human,
                        ),
                    }
                }
                Err(error) => emit_error(format, &error),
            }
        }
        "wait" => {
            let mut selector: Option<String> = None;
            let mut timeout: Option<u64> = None;
            let mut critical_path = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--timeout" => match args.get(index + 1) {
                        Some(value) => match flight_recorder::parse_wait_timeout(value) {
                            Ok(ms) => {
                                timeout = Some(ms);
                                index += 2;
                            }
                            Err(error) => return emit_error(format, &error),
                        },
                        None => {
                            return emit_error(
                                format,
                                &StructuredError::new(
                                    ErrorClass::InvalidInput,
                                    "--timeout requires a value (e.g. 500ms or 5s)",
                                ),
                            )
                        }
                    },
                    "--critical-path" => {
                        critical_path = true;
                        index += 1;
                    }
                    other if other.starts_with('-') => {
                        return unknown_option(
                            "runs wait",
                            other,
                            format,
                            &["--timeout <ms|s>", "--critical-path", "--format"],
                        );
                    }
                    other => {
                        if selector.replace(other.to_string()).is_some() {
                            return emit_error(
                                format,
                                &StructuredError::new(
                                    ErrorClass::InvalidInput,
                                    "runs wait accepts one run id or latest/previous",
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
                    &StructuredError::new(ErrorClass::InvalidInput, "runs wait requires a run id")
                        .with_recovery(
                            "usage: tekmerion runs wait <run-id|latest> --timeout <ms|s>",
                        ),
                );
            };
            if global.contract.limit.is_some()
                || global.contract.cursor.is_some()
                || global.contract.since.is_some()
            {
                return contract_refusal(
                    format,
                    "runs wait",
                    "--limit/--cursor/--since",
                    "wait returns one bounded wait outcome document, not a paginated collection",
                    "remove --limit/--cursor/--since",
                );
            }
            let Some(timeout_ms) = timeout else {
                return emit_error(
                    format,
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        "runs wait requires a bounded --timeout <ms|s>",
                    )
                    .with_recovery("example: tekmerion runs wait latest --timeout 5s --json"),
                );
            };
            match flight_recorder::wait_run(
                &store,
                &selector,
                timeout_ms,
                50,
                &common.repo_root,
                critical_path,
            ) {
                Ok((doc, exit_code)) => {
                    let tree_opts = common.tree_render_options();
                    match cli_contract::emit_doc(
                        "runs",
                        &doc,
                        format,
                        &global.contract,
                        &common.state_dir,
                        common.quiet,
                        |doc| flight_recorder::render_wait_human_opts_with(doc, &tree_opts),
                    ) {
                        Ok(()) => exit_code,
                        Err(error) => emit_error(format, &error),
                    }
                }
                Err(error) => emit_error(format, &error),
            }
        }
        "explain" => {
            let mut selector: Option<String> = None;
            let mut critical_path = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--critical-path" => {
                        critical_path = true;
                        index += 1;
                    }
                    other if other.starts_with('-') => {
                        return unknown_option(
                            "runs explain",
                            other,
                            format,
                            &["--critical-path", "--format"],
                        );
                    }
                    other => {
                        if selector.replace(other.to_string()).is_some() {
                            return emit_error(
                                format,
                                &StructuredError::new(
                                    ErrorClass::InvalidInput,
                                    "runs explain accepts one run id or latest/previous",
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
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        "runs explain requires a run id",
                    )
                    .with_recovery(
                        "usage: tekmerion runs explain <run-id|latest|previous> [--critical-path]",
                    ),
                );
            };
            if global.contract.limit.is_some() || global.contract.cursor.is_some() {
                return contract_refusal(
                    format,
                    "runs explain",
                    "--limit/--cursor",
                    "explain returns one explanation document, not a paginated collection",
                    "remove --limit/--cursor or use `runs events`",
                );
            }
            let since = match global.contract.since.as_deref() {
                Some(value) => match flight_recorder::parse_run_event_since(value) {
                    Ok(filter) => Some(filter),
                    Err(error) => return emit_error(format, &error),
                },
                None => None,
            };
            match flight_recorder::run_explain_json(
                &store,
                &selector,
                &common.repo_root,
                critical_path,
                since,
            ) {
                Ok(doc) => {
                    let tree_opts = common.tree_render_options();
                    output_doc(
                        global,
                        "runs",
                        &doc,
                        format,
                        &common.state_dir,
                        common.quiet,
                        |doc| flight_recorder::render_explain_human_opts_with(doc, &tree_opts),
                    )
                }
                Err(error) => emit_error(format, &error),
            }
        }
        "compare" => {
            if global.contract.limit.is_some()
                || global.contract.cursor.is_some()
                || global.contract.since.is_some()
            {
                return contract_refusal(
                    format,
                    "runs compare",
                    if global.contract.limit.is_some() || global.contract.cursor.is_some() {
                        "--limit/--cursor"
                    } else {
                        "--since"
                    },
                    "compare returns a single comparison document, not a paginated event/run collection",
                    "remove --limit/--cursor/--since or use `runs list`/`runs inspect`",
                );
            }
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
                Ok(doc) => output_doc(
                    global,
                    "runs",
                    &doc,
                    format,
                    &common.state_dir,
                    common.quiet,
                    verify::render_compare_human,
                ),
                Err(error) => emit_error(format, &error),
            }
        }
        "inspect" | "replay" | "resume" | "stop" => {
            let mut selector: Option<String> = None;
            let mut include_events = common.verbose;
            let mut replay = sub == "replay" || sub == "inspect";
            let mut html: Option<String> = None;
            let mut critical_path = false;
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
                    "--critical-path" if sub == "inspect" => {
                        critical_path = true;
                        index += 1;
                    }
                    other if other.starts_with('-') => {
                        return unknown_option(
                            &format!("runs {sub}"),
                            other,
                            format,
                            &[
                                "--events",
                                "--replay",
                                "--no-replay",
                                "--html",
                                "--critical-path",
                                "--format",
                            ],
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
                if global.contract.limit.is_some()
                    || global.contract.cursor.is_some()
                    || global.contract.since.is_some()
                {
                    return contract_refusal(
                        format,
                        "runs resume",
                        "--limit/--cursor/--since",
                        "resume executes a run and does not return a paginated collection",
                        "remove the pagination/--since option",
                    );
                }
                if let Err(error) = cli_contract::validate_verify_fields(&global.contract) {
                    return emit_error(format, &error);
                }
                let mut opts = VerifyOptions::new(&common.repo_root, &common.state_dir);
                opts.format = format;
                opts.verbose = common.verbose;
                opts.quiet = common.quiet;
                opts.color_override = common.color;
                opts.ascii = common.ascii;
                opts.reduced_motion = common.reduced_motion;
                opts.theme = common.theme;
                opts.resume_run = Some(selector.clone());
                opts.contract = global.contract.clone();
                return verify::resume_cli(opts, &selector);
            }
            if sub == "stop" {
                if global.contract.limit.is_some()
                    || global.contract.cursor.is_some()
                    || global.contract.since.is_some()
                {
                    return contract_refusal(
                        format,
                        "runs stop",
                        "--limit/--cursor/--since",
                        "stop returns one run-stop document, not a collection",
                        "remove --limit/--cursor/--since",
                    );
                }
                return run_stop(&store, &selector, format);
            }
            if sub == "replay" {
                if global.contract.limit.is_some()
                    || global.contract.cursor.is_some()
                    || global.contract.since.is_some()
                {
                    return contract_refusal(
                        format,
                        "runs replay",
                        "--limit/--cursor/--since",
                        "replay returns a reconstructed state document, not a collection",
                        "remove --limit/--cursor/--since",
                    );
                }
                match verify::replay_run_json(&store, &selector) {
                    Ok(doc) => output_doc(
                        global,
                        "runs",
                        &doc,
                        format,
                        &common.state_dir,
                        common.quiet,
                        |doc| format!("{}\n", json::encode(doc)),
                    ),
                    Err(error) => emit_error(format, &error),
                }
            } else {
                if global.contract.limit.is_some() || global.contract.cursor.is_some() {
                    return contract_refusal(
                        format,
                        "runs inspect",
                        "--limit/--cursor",
                        "inspect returns one run document; event slicing is not paginated",
                        "remove --limit/--cursor or use `runs list`",
                    );
                }
                if global.contract.since.is_some() && !include_events {
                    return contract_refusal(
                        format,
                        "runs inspect",
                        "--since",
                        "--since filters the recorded event list and requires --events",
                        "add --events or remove --since",
                    );
                }
                match verify::inspect_run_json(
                    &store,
                    &selector,
                    include_events,
                    replay,
                    &common.repo_root,
                    critical_path,
                ) {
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
                        let doc = if let Some(since) = global.contract.since.as_deref() {
                            match flight_recorder::parse_run_event_since(since) {
                                Ok(flight_recorder::RunEventSince::Sequence(min)) => {
                                    cli_contract::filter_events_doc(
                                        &doc,
                                        cli_contract::SinceFilter::Sequence(min),
                                    )
                                }
                                Ok(flight_recorder::RunEventSince::ElapsedMs(min)) => {
                                    cli_contract::filter_events_doc(
                                        &doc,
                                        cli_contract::SinceFilter::ElapsedMs(min),
                                    )
                                }
                                Err(error) => return emit_error(format, &error),
                            }
                        } else {
                            doc
                        };
                        {
                            let tree_opts = common.tree_render_options();
                            output_doc(
                                global,
                                "runs",
                                &doc,
                                format,
                                &common.state_dir,
                                common.quiet,
                                |doc| {
                                    verify::render_inspect_human_with_options(doc, true, &tree_opts)
                                },
                            )
                        }
                    }
                    Err(error) => emit_error(format, &error),
                }
            }
        }
        other => {
            let suggestion = suggest(
                other,
                &[
                    "list", "inspect", "status", "wait", "events", "explain", "resume", "replay",
                    "stop", "compare",
                ],
            );
            let mut error = StructuredError::new(
                ErrorClass::InvalidInput,
                format!("unknown runs subcommand {other:?}"),
            )
            .with_recovery("usage: tekmerion runs list|inspect|status|wait|events|explain|resume|replay|compare|stop");
            if let Some(suggestion) = suggestion {
                error = error.with_recovery(format!(
                    "did you mean `runs {suggestion}`? usage: tekmerion runs list|inspect|status|wait|events|explain|resume|replay|compare|stop"
                ));
            }
            emit_error(format, &error)
        }
    }
}

fn render_prune_human(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "prune dry_run={} removed={} removed_bytes={} retained={} runs_before={} runs_after={} bytes_before={} bytes_after={} within_bounds={}\n",
        doc.get("dry_run").and_then(Json::as_bool).unwrap_or(false),
        doc.get("removed").and_then(Json::as_u64).unwrap_or(0),
        doc.get("removed_bytes").and_then(Json::as_u64).unwrap_or(0),
        doc.get("retained").and_then(Json::as_array).map(|a| a.len()).unwrap_or(0),
        doc.get("runs_before").and_then(Json::as_u64).unwrap_or(0),
        doc.get("runs_after").and_then(Json::as_u64).unwrap_or(0),
        doc.get("bytes_before").and_then(Json::as_u64).unwrap_or(0),
        doc.get("bytes_after").and_then(Json::as_u64).unwrap_or(0),
        doc.get("within_bounds").and_then(Json::as_bool).unwrap_or(false)
    ));
    if let Some(Json::Arr(removed)) = doc.get("removed_run_ids") {
        for id in removed {
            if let Some(id) = id.as_str() {
                out.push_str(&format!("  removed: {id}\n"));
            }
        }
    }
    if let Some(Json::Arr(protected)) = doc.get("protected") {
        for item in protected {
            out.push_str(&format!(
                "  protected: {} ({})\n",
                item.get("run_id").and_then(Json::as_str).unwrap_or("?"),
                item.get("reason").and_then(Json::as_str).unwrap_or("?")
            ));
        }
    }
    out
}

fn run_stop(store: &RunStore, selector: &str, format: OutputFormat) -> i32 {
    if !proc::process_control_supported() {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::Unsupported,
                "process-group stop signalling requires Unix process groups and is unsupported on this platform"
                    .to_string(),
            )
            .with_recovery("stop the process using the host's native process management"),
        );
    }
    let (meta, _paths) = match flight_recorder::resolve_selector(store, selector) {
        Ok(found) => found,
        Err(error) => return emit_error(format, &error),
    };
    let alive_before = proc::process_alive(meta.pid);
    let sent = if alive_before {
        #[cfg(unix)]
        {
            proc::signal_process_group(meta.pid as i32, libc::SIGTERM)
                || proc::signal_process_group(meta.pid as i32, libc::SIGTERM)
        }
        #[cfg(not(unix))]
        {
            false
        }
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
        Err(error) => return emit_error(error_format_hint(global, args), &error),
    };
    let format = common.format;
    let mut search: Option<String> = None;
    let mut selector: Option<String> = None;
    let mut branch_dump: Option<String> = None;
    let mut dependencies = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--branch-dump" => match args.get(index + 1) {
                Some(value) if !value.starts_with('-') => {
                    branch_dump = Some(value.clone());
                    index += 2;
                }
                _ => {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "--branch-dump requires a dump path",
                        )
                        .with_recovery("example: tekmerion explain --branch-dump research/receipts/t11_126_11-measurements/run11_dump.txt")
                        .with_detail(Json::object([
                            ("reason_code", Json::Str("missing-option-value".to_string())),
                            ("flag", Json::Str("--branch-dump".to_string())),
                        ])),
                    )
                }
            },
            "--search" => match args.get(index + 1) {
                Some(value) => {
                    search = Some(value.clone());
                    index += 2;
                }
                None => {
                    return emit_error(
                        format,
                        &StructuredError::new(ErrorClass::InvalidInput, "--search requires text")
                            .with_detail(Json::object([
                                ("reason_code", Json::Str("missing-option-value".to_string())),
                                ("flag", Json::Str("--search".to_string())),
                            ])),
                    )
                }
            },
            "--dependencies" => {
                dependencies = true;
                index += 1;
            }
            other if other.starts_with('-') => {
                return unknown_option(
                    "explain",
                    other,
                    format,
                    &["--search", "--dependencies", "--branch-dump", "--format"],
                );
            }
            other => {
                if selector.replace(other.to_string()).is_some() {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "explain accepts one obstruction id",
                        )
                        .with_detail(Json::object([(
                            "reason_code",
                            Json::Str("too-many-arguments".to_string()),
                        )])),
                    );
                }
                index += 1;
            }
        }
    }
    if branch_dump.is_some() && (search.is_some() || selector.is_some() || dependencies) {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "explain --branch-dump accepts no obstruction id, --search or --dependencies",
            )
            .with_recovery(
                "use `tekmerion explain --branch-dump <path> [--format human|json|ndjson]`",
            )
            .with_detail(Json::object([(
                "reason_code",
                Json::Str("conflicting-branch-dump-options".to_string()),
            )])),
        );
    }
    if let Some(query) = search.or_else(|| selector.clone().filter(|s| s.starts_with("search:"))) {
        let query = query.trim_start_matches("search:");
        return match failure_explain::search_diagnostics(&common.repo_root, query, 100_000) {
            Ok(doc) => {
                let context = cli_contract::pagination_context("explain search", &[query]);
                let doc = match cli_contract::paginate_doc(
                    &doc,
                    "matches",
                    Some(50),
                    &context,
                    &global.contract,
                ) {
                    Ok(doc) => doc,
                    Err(error) => return emit_error(format, &error),
                };
                output_doc(
                    global,
                    "explain",
                    &doc,
                    format,
                    &common.state_dir,
                    false,
                    |doc| {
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
                    },
                )
            }
            Err(error) => emit_error(
                format,
                &StructuredError::new(ErrorClass::InvalidInput, error),
            ),
        };
    }
    if global.contract.limit.is_some() || global.contract.cursor.is_some() {
        return contract_refusal(
            format,
            "explain",
            "--limit/--cursor",
            "pagination applies only to `explain --search` (a collection); a single obstruction explanation is one document",
            "use --limit/--cursor with --search",
        );
    }
    if let Some(path) = branch_dump {
        return match branch_explain::explain_branch_dump(Path::new(&path)) {
            Ok(doc) => output_doc(
                global,
                "explain",
                &doc,
                format,
                &common.state_dir,
                false,
                branch_explain::render_branch_explain_human,
            ),
            Err(error) => {
                let class = match error.class {
                    "not-found" => ErrorClass::NotFound,
                    "unsupported" => ErrorClass::Unsupported,
                    "refused" => ErrorClass::Refused,
                    "resource-exhausted" => ErrorClass::ResourceExhausted,
                    "internal" => ErrorClass::Internal,
                    _ => ErrorClass::InvalidInput,
                };
                let mut detail = error.detail.clone();
                detail.insert(
                    "reason_code".into(),
                    Json::Str(error.reason_code.to_string()),
                );
                if let Some(file) = &error.file {
                    detail.insert("file".into(), Json::Str(file.clone()));
                }
                let mut structured = StructuredError::new(class, error.message.clone())
                    .with_recovery(
                        "pass a committed branch dump path; `tekmerion help explain` documents the format and bounds",
                    )
                    .with_recovery_command("tekmerion help explain")
                    .with_detail(Json::Obj(detail));
                structured = structured.with_location(diagnostics::location_document(
                    &[
                        ("phase", Some("branch-dump-read")),
                        ("stage", Some("explain --branch-dump")),
                        ("file", error.file.as_deref()),
                        ("branch", None),
                        ("dependency", None),
                        ("target", None),
                        ("operation", Some("explain --branch-dump")),
                    ],
                    &[
                        ("branch", "no branch index is recorded in the dump header"),
                        (
                            "dependency",
                            "the dump does not name a dependency obligation",
                        ),
                        ("target", "the dump does not name a coverage target"),
                    ],
                ));
                emit_error(format, &structured)
            }
        };
    }
    let Some(selector) = selector else {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "explain requires an obstruction id",
            )
            .with_recovery("example: tekmerion explain 0180002735f9")
            .with_detail(Json::object([(
                "reason_code",
                Json::Str("missing-obstruction-id".to_string()),
            )]))
            .with_recovery_command("tekmerion diagnostics --search resource_exhaustion"),
        );
    };
    let explain_options = failure_explain::ExplainOptions { dependencies };
    match failure_explain::explain_failure_with_options(
        &common.repo_root,
        &selector,
        explain_options,
    ) {
        Ok(doc) => output_doc(
            global,
            "explain",
            &doc,
            format,
            &common.state_dir,
            false,
            failure_explain::render_explain_human,
        ),
        Err(message) => {
            if let Some(rest) = message.strip_prefix("not-found:") {
                let mut error = StructuredError::new(
                    ErrorClass::NotFound,
                    format!("obstruction id {rest:?} not found in research/failures"),
                )
                .with_recovery(
                    "search with `tekmerion diagnostics --search <text>` or inspect research/failures/index.json ids",
                )
                .with_detail(Json::object([
                    ("reason_code", Json::Str("not-found".to_string())),
                    ("selector", Json::Str(rest.to_string())),
                    (
                        "file",
                        Json::Str(failure_explain::FAILURES_DIR.to_string()),
                    ),
                ]));
                if diagnostics::is_safe_arg(rest) {
                    error = error
                        .with_recovery_command(format!("tekmerion diagnostics --search {rest}"));
                }
                emit_error(format, &error)
            } else if let Some(rest) = message.strip_prefix("ambiguous:") {
                let mut parts = rest.splitn(2, ':');
                let prefix = parts.next().unwrap_or("");
                let candidates = parts.next().unwrap_or("");
                let candidate_list: Vec<Json> = candidates
                    .split(',')
                    .filter(|item| !item.is_empty())
                    .map(|item| Json::Str(item.to_string()))
                    .collect();
                emit_error(
                    format,
                    &StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("obstruction id prefix {prefix:?} is ambiguous"),
                    )
                    .with_recovery(format!(
                        "use a longer prefix or one of the exact ids: {candidates}"
                    ))
                    .with_detail(Json::object([
                        ("reason_code", Json::Str("ambiguous-prefix".to_string())),
                        ("selector", Json::Str(prefix.to_string())),
                        ("candidates", Json::Arr(candidate_list)),
                    ])),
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
        Err(error) => return emit_error(error_format_hint(global, args), &error),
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
    output_doc(
        global,
        "capabilities",
        &doc,
        format,
        &common.state_dir,
        false,
        |_| cli_support::render_capabilities_human(),
    )
}

// ---------------------------------------------------------------------------
// coverage
// ---------------------------------------------------------------------------

fn cmd_coverage(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(error_format_hint(global, args), &error),
    };
    let format = common.format;
    let mut filters = CoverageFilters::default();
    let mut include_rows = false;
    let mut include_leverage = true;
    let mut deps: Option<String> = None;
    let mut html: Option<String> = None;
    let mut group_by: Option<String> = None;
    let mut include_opportunities = false;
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
            "--group-by" => match value_flag(args, index, arg) {
                Ok(v) => {
                    let normalized = v.trim().to_ascii_lowercase();
                    if normalized != "obstruction" && normalized != "arithmetic-family" {
                        return emit_error(
                            format,
                            &StructuredError::new(
                                ErrorClass::InvalidInput,
                                format!(
                                    "unknown --group-by {v:?}; expected obstruction|arithmetic-family"
                                ),
                            )
                            .with_recovery(
                                "pass --group-by obstruction or --group-by arithmetic-family",
                            ),
                        );
                    }
                    group_by = Some(normalized);
                    index += 2;
                }
                Err(e) => return emit_error(format, &e),
            },
            "--opportunities" => {
                include_opportunities = true;
                index += 1;
            }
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
                        "--group-by",
                        "--opportunities",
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

    let paginate = global.contract.limit.is_some() || global.contract.cursor.is_some();
    let include_rows_effective = include_rows || html.is_some() || paginate;
    let mut filter_parts: Vec<String> = Vec::new();
    for (name, value) in [
        ("arch", &filters.arch),
        ("family", &filters.family),
        ("op", &filters.op),
        ("status", &filters.status),
        ("solver", &filters.solver),
        ("provenance", &filters.provenance),
        ("construction", &filters.construction),
        ("search", &filters.search),
        ("deps", &deps),
    ] {
        if let Some(value) = value {
            filter_parts.push(format!("{name}={value}"));
        }
    }
    if let Some(value) = &group_by {
        filter_parts.push(format!("group_by={value}"));
    }
    if include_opportunities {
        filter_parts.push("opportunities=true".to_string());
    }
    let filter_refs: Vec<&str> = filter_parts.iter().map(String::as_str).collect();
    let context = cli_contract::pagination_context("coverage", &filter_refs);
    let iterations = if watch { watch_iterations } else { Some(1) };
    let mut iteration = 0u64;
    loop {
        let dashboard = match coverage::build_dashboard_ext(
            &common.repo_root,
            &filters,
            include_rows_effective,
            include_leverage,
            deps.as_deref(),
            group_by.as_deref(),
            include_opportunities,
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
        let dashboard = if paginate {
            match cli_contract::paginate_doc(
                &dashboard,
                "rows",
                Some(100),
                &context,
                &global.contract,
            ) {
                Ok(doc) => doc,
                Err(error) => return emit_error(format, &error),
            }
        } else {
            dashboard
        };
        let result = match format {
            OutputFormat::Human => output_doc(
                global,
                "coverage",
                &dashboard,
                format,
                &common.state_dir,
                common.quiet,
                |doc| {
                    let mut out = coverage::render_dashboard_human(doc, common.verbose);
                    if watch {
                        out.push_str(&format!("# watch tick {}\n", iteration + 1));
                    }
                    out
                },
            ),
            OutputFormat::Json => output_doc(
                global,
                "coverage",
                &dashboard,
                format,
                &common.state_dir,
                false,
                |_| String::new(),
            ),
            OutputFormat::Ndjson => {
                if dashboard.get("rows").and_then(Json::as_array).is_some()
                    && !global.contract.summary
                {
                    match cli_contract::emit_ndjson_rows(
                        "coverage",
                        &dashboard,
                        "rows",
                        &global.contract,
                        &common.state_dir,
                    ) {
                        Ok(()) => 0,
                        Err(error) => emit_error(format, &error),
                    }
                } else {
                    output_doc(
                        global,
                        "coverage",
                        &dashboard,
                        format,
                        &common.state_dir,
                        false,
                        |_| String::new(),
                    )
                }
            }
        };
        if result != 0 {
            return result;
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
    let result = output_doc(
        global,
        "doctor",
        &doc,
        format,
        &state_dir,
        false,
        doctor::render_doctor_human,
    );
    if result != 0 {
        return result;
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
    output_doc(
        global,
        "config",
        &doc,
        common.format,
        &common.state_dir,
        false,
        |_| {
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
        },
    )
}

fn cmd_stats(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(error_format_hint(global, args), &error),
    };
    for arg in args {
        if arg.starts_with('-') {
            return unknown_option("stats", arg, common.format, &["--format"]);
        }
    }
    let store = RunStore::new(&common.state_dir);
    match cli_support::stats_json(&store) {
        Ok(doc) => output_doc(
            global,
            "stats",
            &doc,
            common.format,
            &common.state_dir,
            false,
            cli_support::render_stats_human,
        ),
        Err(error) => emit_error(
            common.format,
            &StructuredError::new(ErrorClass::Internal, error),
        ),
    }
}

fn cmd_diagnostics(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(error_format_hint(global, args), &error),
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
    match failure_explain::search_diagnostics(&common.repo_root, &query, 100_000) {
        Ok(doc) => {
            let context = cli_contract::pagination_context("diagnostics", &[query.as_str()]);
            let doc = match cli_contract::paginate_doc(
                &doc,
                "matches",
                Some(limit),
                &context,
                &global.contract,
            ) {
                Ok(doc) => doc,
                Err(error) => return emit_error(common.format, &error),
            };
            output_doc(
                global,
                "diagnostics",
                &doc,
                common.format,
                &common.state_dir,
                false,
                |doc| {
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
                },
            )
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
        Err(error) => return emit_error(error_format_hint(global, args), &error),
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
                return output_doc(
                    global,
                    "deps",
                    &doc,
                    common.format,
                    &common.state_dir,
                    false,
                    |doc| {
                        let mut out = String::new();
                        out.push_str(&format!("dependencies for task {selector}\n"));
                        out.push_str(&format!("  {}\n", json::encode(doc)));
                        out
                    },
                );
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
            output_doc(
                global,
                "deps",
                &doc,
                common.format,
                &common.state_dir,
                false,
                |doc| {
                    format!(
                        "capability dependency exploration:\n  {}\n",
                        json::encode(doc)
                    )
                },
            )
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
        Err(error) => return emit_error(error_format_hint(global, args), &error),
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
        Ok(doc) => output_doc(
            global,
            "bench",
            &doc,
            common.format,
            &common.state_dir,
            false,
            |doc| {
                let mut out = String::new();
                out.push_str(&format!(
                    "benchmark on {} ({} bytes, {} iteration(s))\n",
                    doc.get("fixture").and_then(Json::as_str).unwrap_or("?"),
                    doc.get("fixture_bytes")
                        .map(coverage::json_display)
                        .unwrap_or_default(),
                    doc.get("iterations")
                        .map(coverage::json_display)
                        .unwrap_or_default()
                ));
                for key in ["uninstrumented", "instrumented"] {
                    if let Some(stats) = doc.get(key) {
                        out.push_str(&format!(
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
                        ));
                    }
                }
                out.push_str(&format!(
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
                ));
                out
            },
        ),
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
        Err(error) => return emit_error(error_format_hint(global, args), &error),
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
    match cli_discovery::search_json(&common.repo_root, &query, 100_000) {
        Ok(doc) => {
            let context = cli_contract::pagination_context("search", &[query.as_str()]);
            let doc = match cli_contract::paginate_doc(
                &doc,
                "matches",
                Some(limit),
                &context,
                &global.contract,
            ) {
                Ok(doc) => doc,
                Err(error) => return emit_error(format, &error),
            };
            output_doc(
                global,
                "search",
                &doc,
                format,
                &common.state_dir,
                false,
                cli_discovery::render_search_human,
            )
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
        Err(error) => return emit_error(error_format_hint(global, args), &error),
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
            Ok(doc) => output_doc(
                global,
                "schema",
                &doc,
                format,
                &common.state_dir,
                false,
                |doc| format!("{}\n", json::encode(doc)),
            ),
            Err(error) => emit_error(format, &error.to_structured_error()),
        },
        None => match cli_discovery::schema_list_json(&common.repo_root) {
            Ok(doc) => output_doc(
                global,
                "schema",
                &doc,
                format,
                &common.state_dir,
                false,
                cli_discovery::render_schema_list_human,
            ),
            Err(error) => emit_error(format, &error.to_structured_error()),
        },
    }
}

fn cmd_status(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(error_format_hint(global, args), &error),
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
    output_doc(
        global,
        "status",
        &doc,
        format,
        &common.state_dir,
        false,
        cli_discovery::render_status_human,
    )
}

fn cmd_inspect(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(error_format_hint(global, args), &error),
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
    if let Err(error) =
        cli_contract::validate_since_value("inspect", global.contract.since.as_deref())
    {
        return emit_error(format, &error);
    }
    if global.contract.since.is_some() && !include_events {
        return contract_refusal(
            format,
            "inspect",
            "--since",
            "--since filters a recorded run event list and requires --events",
            "add --events or remove --since",
        );
    }
    match cli_discovery::inspect_target(
        &common.repo_root,
        &common.state_dir,
        &target,
        kind.as_deref(),
        include_events,
        replay,
    ) {
        Ok(doc) => {
            let doc = if let Some(since) = global.contract.since.as_deref() {
                match cli_contract::parse_since_for("inspect", since) {
                    Ok(filter) => cli_contract::filter_events_doc(&doc, filter),
                    Err(error) => return emit_error(format, &error),
                }
            } else {
                doc
            };
            output_doc(
                global,
                "inspect",
                &doc,
                format,
                &common.state_dir,
                false,
                cli_discovery::render_inspect_human,
            )
        }
        Err(error) => emit_error(format, &error),
    }
}

fn cmd_diff(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(error_format_hint(global, args), &error),
    };
    let mut format = common.format;
    let mut json_alias = false;
    let mut against: Option<String> = None;
    let mut selectors: Vec<String> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json_alias = true;
                index += 1;
            }
            "--against" => {
                let Some(value) = args.get(index + 1) else {
                    return emit_error(
                        format,
                        &StructuredError::new(
                            ErrorClass::InvalidInput,
                            "--against requires a git ref",
                        )
                        .with_recovery("example: tekmerion diff --against HEAD --format json"),
                    );
                };
                against = Some(value.clone());
                index += 2;
            }
            other if other.starts_with('-') => {
                return unknown_option(
                    "diff",
                    other,
                    format,
                    &[
                        "--against",
                        "--json",
                        "--summary",
                        "--fields",
                        "--max-output-bytes",
                        "--artifact-ref",
                    ],
                );
            }
            other => {
                selectors.push(other.to_string());
                index += 1;
            }
        }
    }
    if json_alias {
        format = OutputFormat::Json;
    }
    if let Some(reference) = against {
        if !selectors.is_empty() {
            return emit_error(
                format,
                &StructuredError::new(
                    ErrorClass::InvalidInput,
                    "diff --against accepts no run ids",
                )
                .with_recovery("usage: tekmerion diff --against <git-ref>"),
            );
        }
        return match evidence_intelligence::diff_command(
            &common.repo_root,
            &common.state_dir,
            &reference,
        ) {
            Ok(doc) => output_doc(
                global,
                "diff",
                &doc,
                format,
                &common.state_dir,
                false,
                evidence_intelligence::render_diff_human,
            ),
            Err(error) => emit_error(format, &error),
        };
    }
    if selectors.len() != 2 {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "diff requires --against <ref> or two run ids",
            )
            .with_recovery(
                "usage: tekmerion diff --against HEAD | tekmerion diff <run-id-a> <run-id-b>",
            ),
        );
    }
    let store = RunStore::new(&common.state_dir);
    match verify::compare_runs_json(&store, &selectors[0], &selectors[1]) {
        Ok(doc) => output_doc(
            global,
            "diff",
            &doc,
            format,
            &common.state_dir,
            false,
            verify::render_compare_human,
        ),
        Err(error) => emit_error(format, &error),
    }
}

fn cmd_impact(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(error_format_hint(global, args), &error),
    };
    let format = common.format;
    let mut artifact: Option<String> = None;
    for arg in args {
        if arg.starts_with('-') {
            return unknown_option(
                "impact",
                arg,
                format,
                &[
                    "--format",
                    "--json",
                    "--ndjson",
                    "--summary",
                    "--fields",
                    "--max-output-bytes",
                    "--artifact-ref",
                    "--output",
                    "--offline",
                    "--reproducible",
                ],
            );
        }
        if artifact.replace(arg.clone()).is_some() {
            return emit_error(
                format,
                &StructuredError::new(
                    ErrorClass::InvalidInput,
                    "impact accepts exactly one artifact",
                )
                .with_recovery("usage: tekmerion impact <artifact>"),
            );
        }
    }
    let Some(artifact) = artifact else {
        return emit_error(
            format,
            &StructuredError::new(ErrorClass::InvalidInput, "impact requires an artifact")
                .with_recovery("example: tekmerion impact bound_derivation --format json"),
        );
    };
    match evidence_intelligence::impact_command(&common.repo_root, &common.state_dir, &artifact) {
        Ok(doc) => output_doc(
            global,
            "impact",
            &doc,
            format,
            &common.state_dir,
            false,
            evidence_intelligence::render_impact_human,
        ),
        Err(error) => emit_error(format, &error),
    }
}

fn cmd_evidence(global: &GlobalArgs, args: &[String]) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(error_format_hint(global, args), &error),
    };
    let format = common.format;
    let mut positionals: Vec<String> = Vec::new();
    for arg in args {
        if arg.starts_with('-') {
            return unknown_option(
                "evidence",
                arg,
                format,
                &[
                    "inspect",
                    "export",
                    "--format",
                    "--json",
                    "--ndjson",
                    "--summary",
                    "--fields",
                    "--max-output-bytes",
                    "--output",
                    "--artifact-ref",
                    "--offline",
                    "--reproducible",
                ],
            );
        }
        positionals.push(arg.clone());
    }
    if positionals.len() != 2 {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                "evidence requires a subcommand and a target",
            )
            .with_recovery("usage: tekmerion evidence inspect|export <certificate-id-or-path>"),
        );
    }
    let subcommand = positionals[0].trim().to_ascii_lowercase();
    if subcommand != "inspect" && subcommand != "export" {
        return emit_error(
            format,
            &StructuredError::new(
                ErrorClass::InvalidInput,
                format!("unknown evidence subcommand {subcommand:?}; expected inspect|export"),
            )
            .with_recovery("usage: tekmerion evidence inspect|export <certificate-id-or-path>"),
        );
    }
    let include_payload =
        subcommand == "export" && !global.contract.summary && !global.contract.artifact_ref;
    match evidence_intelligence::evidence_command(
        &common.repo_root,
        &positionals[1],
        include_payload,
    ) {
        Ok(doc) => output_doc(
            global,
            "evidence",
            &doc,
            format,
            &common.state_dir,
            false,
            evidence_intelligence::render_evidence_human,
        ),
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

fn render_schema_reference_human(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "command: {}\noutput_schema: {}\nschema_path: {}\navailable: {}\noutcome_taxonomy: {} ({})\nnote: {}\n",
        doc.get("command").and_then(Json::as_str).unwrap_or("?"),
        doc.get("output_schema")
            .and_then(Json::as_str)
            .unwrap_or("?"),
        doc.get("schema_path")
            .and_then(Json::as_str)
            .unwrap_or("(inline; no committed schema file)"),
        doc.get("available")
            .and_then(Json::as_bool)
            .map(|v| v.to_string())
            .unwrap_or_else(|| "false".to_string()),
        doc.get("outcome_taxonomy")
            .and_then(Json::as_str)
            .unwrap_or("?"),
        doc.get("outcome_taxonomy_path")
            .and_then(Json::as_str)
            .unwrap_or("?"),
        doc.get("note").and_then(Json::as_str).unwrap_or("")
    ));
    out
}

fn emit_schema_reference(global: &GlobalArgs, command: &str) -> i32 {
    let common = match resolve_common(global, false) {
        Ok(common) => common,
        Err(error) => return emit_error(scraped_format(&[]), &error),
    };
    let doc = cli_contract::schema_reference(command);
    match cli_contract::emit_doc(
        command,
        &doc,
        common.format,
        &global.contract,
        &common.state_dir,
        false,
        render_schema_reference_human,
    ) {
        Ok(()) => 0,
        Err(error) => emit_error(common.format, &error),
    }
}

fn output_doc<F>(
    global: &GlobalArgs,
    command: &str,
    doc: &Json,
    format: OutputFormat,
    state_dir: &Path,
    quiet: bool,
    human: F,
) -> i32
where
    F: FnOnce(&Json) -> String,
{
    match cli_contract::emit_doc(
        command,
        doc,
        format,
        &global.contract,
        state_dir,
        quiet,
        human,
    ) {
        Ok(()) => 0,
        Err(error) => emit_error(format, &error),
    }
}

fn contract_refusal(
    format: OutputFormat,
    command: &str,
    flag: &str,
    reason: &str,
    recovery: &str,
) -> i32 {
    let detail = Json::object([
        (
            "reason_code",
            Json::Str("unsupported-flag-for-command".to_string()),
        ),
        ("flag", Json::Str(flag.to_string())),
        ("command", Json::Str(command.to_string())),
        ("reason", Json::Str(reason.to_string())),
    ]);
    emit_error(
        format,
        &StructuredError::new(
            ErrorClass::Unsupported,
            format!("option {flag} is not supported for `{command}`: {reason}"),
        )
        .with_recovery(recovery)
        .with_detail(detail),
    )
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

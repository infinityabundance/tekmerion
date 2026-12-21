//! Frontier self-discovery, schema introspection, search, machine-readable
//! help, dynamic completion helpers, read-only status and artifact inspection
//! for the native Rust CLI (T11.133.1–.2). **Not on the verdict path.**
//!
//! Everything here reads committed repository files or reuses existing native
//! parsers/diagnostic modules. No Python is invoked, no network is used, and
//! no command in this module mutates the repository or the run journal
//! (except the explicit `verify`/`check` alias that lives in `verify.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::claim as claim_mod;
use crate::tools::coverage;
use crate::tools::coverage_frontier;
use crate::tools::coverage_lattice;
use crate::tools::doctor;
use crate::tools::evidence_bundle;
use crate::tools::execution_event::{RunStore, DEFAULT_STATE_DIR};
use crate::tools::json::{self, Json};
use crate::tools::observability::{ErrorClass, StructuredError};
use crate::tools::proc;
use crate::tools::refcheck;
use crate::tools::sha256;
use crate::tools::verify::{self, TargetKind, TOOL_VERSION};

pub const HELP_SCHEMA: &str = "tekmerion.help/1";
pub const SCHEMA_LIST_SCHEMA: &str = "tekmerion.schema-list/1";
pub const SEARCH_SCHEMA: &str = "tekmerion.search/1";
pub const STATUS_SCHEMA: &str = "tekmerion.status/1";
pub const INSPECT_SCHEMA: &str = "tekmerion.inspect/1";
pub const INTERFACE_MANIFEST_VERSION: &str = "tekmerion.capabilities-cli/1";
pub const CAPABILITIES_CLI_SCHEMA_PATH: &str = "schemas/tekmerion.capabilities-cli.v1.json";
pub const HIDDEN_COMPLETION_COMMAND: &str = "__complete";
pub const SCHEMAS_DIR: &str = "schemas";
pub const SEARCH_DEFAULT_LIMIT: usize = 25;

// ---------------------------------------------------------------------------
// Command metadata / machine-readable help
// ---------------------------------------------------------------------------

pub struct CommandHelp {
    pub name: &'static str,
    pub summary: &'static str,
    pub usage: &'static str,
    pub arguments: &'static [&'static str],
    pub options: &'static [&'static str],
    pub related: &'static [&'static str],
    pub alias_of: Option<&'static str>,
    pub examples: &'static [&'static str],
    pub notes: &'static [&'static str],
}

const VERIFY_OPTIONS: &[&str] = &[
    "--kind <auto|certificate|claim|task|evidence-bundle>",
    "--format <human|json|ndjson>",
    "--json",
    "--ndjson",
    "--schema (flag: print applicable output schema reference)",
    "--summary",
    "--fields <a,b,c>",
    "--detail <compact|full>",
    "--max-output-bytes <N>",
    "--output <path>",
    "--since <seq|nms|ns>",
    "--artifact-ref",
    "--explain",
    "--non-interactive",
    "--offline",
    "--reproducible",
    "--jobs <1>",
    "--max-attempts <1>",
    "--verbose",
    "--quiet",
    "--memory-limit <bytes|K|M|G>",
    "--cpu-limit <ms|s>",
    "--timeout <ms|s>",
    "--state-dir <dir>",
    "--repo <dir>",
    "--dry-run",
    "--plan",
    "--recompute / --force",
    "--cache-explain",
    "--pause-after <stage|role|phase>",
    "--stall-ms <ms>",
    "--notify",
    "--detach",
    "--color <auto|always|never>",
    "--ascii",
    "--reduced-motion",
    "--theme <default|monochrome|high-contrast>",
    "--tree <expanded|compact|collapsed>",
    "--tree-depth <1..8>",
    "--tree-expand <1..8>",
    "--presentation <compact|detailed|interactive>",
    "--profile <name>",
    "--config <path>",
];

pub const COMMAND_HELP: &[CommandHelp] = &[
    CommandHelp {
        name: "verify",
        summary: "Verify a native certificate, task id, claim JSON file, or evidence-bundle manifest; emits live execution events plus a completion report.",
        usage: "tekmerion verify <target> [options]",
        arguments: &["<target>: native certificate path, task id, tekmerion.claim/1 file, or evidence-bundle manifest"],
        options: VERIFY_OPTIONS,
        related: &["check", "inspect", "runs", "status", "explain"],
        alias_of: None,
        examples: &[
            "tekmerion verify tests/fixtures/native/add_comm_8.cert --format json",
            "tekmerion verify arm.bignum_add.BIGNUM_ADD_CORRECT --format json",
            "tekmerion verify tests/fixtures/native/add_comm_8.cert --plan --json",
        ],
        notes: &[
            "run id: the authoritative checker path is crate::native::check / crate::native::lrat::check via refcheck::diagnose_with_control; telemetry and renderers never change the verdict",
            "check is an exact alias of verify (same execution path, verdict and exit codes)",
            "--plan emits the read-only pre-execution plan (tekmerion.execution-plan/1) without executing verification or creating a run journal; --dry-run keeps its existing tekmerion.verification-plan/1 contract",
            "--plan/--dry-run refuse execution-control combinations (--detach, --pause-after, --notify)",
            "idempotent: an equivalent request reuses verified evidence only when target/input, semantics, options/policy, dependencies and assumptions match and integrity checks pass; the completion report records execution_reuse (reused or recomputed with reasons); --recompute/--force bypasses reuse; an equivalent running request is refused with its run id instead of duplicated",
            "presentation: --presentation compact|detailed|interactive views the same execution events/completion report/run journal; compact is the default; --verbose/--detail full map to detailed; interactive is TTY-adaptive, capped at 12 Hz and degrades cleanly (no animation) in CI/non-TTY/reduced-motion/--non-interactive/--reproducible",
            "theme/tree options are presentation-only: --theme default|monochrome|high-contrast (precedence explicit --theme > TEKMERION_THEME > default) changes only ANSI styling of human output; non-TTY/CI/NO_COLOR emit zero ESC bytes for every theme; --tree/--tree-depth affect only human critical-path trees (JSON/NDJSON and verdicts unchanged)",
            "semantic mathematical progress: execution events carry additive mathematical_progress (current_operation, why_needed, latest_achievement, determinacy, stall state) derived from real checker stages/claim roles, or explicit unavailable with a reason; spinners never imply mathematical progress",
        ],
    },
    CommandHelp {
        name: "check",
        summary: "Authoritative evidence/certificate/claim checking entry point; exact alias of `verify` (same execution path, verdict and exit codes).",
        usage: "tekmerion check <target> [options]",
        arguments: &["<target>: native certificate path, task id, tekmerion.claim/1 file, or evidence-bundle manifest"],
        options: VERIFY_OPTIONS,
        related: &["verify", "inspect", "runs", "status", "explain"],
        alias_of: Some("verify"),
        examples: &["tekmerion check tests/fixtures/native/add_comm_8.cert --format json"],
        notes: &[
            "no duplicate execution path or divergent verdict logic: check dispatches to the same command implementation as verify",
            "the emitted completion report keeps operation=\"verify\" so consumers see one canonical schema",
        ],
    },
    CommandHelp {
        name: "explain",
        summary: "Explain a committed failure/obstruction id (exact id or unique prefix) from research/failures as compact tekmerion.obstruction-explanation/1 with five-question diagnostic, or explain a committed branch dump with exact carry-column linear algebra.",
        usage: "tekmerion explain <obstruction-id> [--dependencies] [--branch-dump <path>] [--search <text>] [--format human|json|ndjson]",
        arguments: &["<obstruction-id>: exact id or unique prefix in research/failures (or --branch-dump <path>)"],
        options: &[
            "--dependencies",
            "--branch-dump <path>",
            "--search <text>",
            "--format <human|json|ndjson>",
            "--json",
            "--ndjson",
            "--schema",
            "--summary",
            "--fields <a,b>",
            "--limit <N>",
            "--cursor <token>",
            "--detail <compact|full>",
            "--max-output-bytes <N>",
            "--output <path>",
            "--artifact-ref",
            "--non-interactive",
            "--offline",
            "--reproducible",
        ],
        related: &["diagnostics", "deps", "search", "inspect", "status"],
        alias_of: None,
        examples: &[
            "tekmerion explain 0180002735f9 --format json",
            "tekmerion explain b893cbf384f --dependencies --json",
            "tekmerion explain --branch-dump research/receipts/t11_126_11-measurements/run11_dump.txt --format json",
        ],
        notes: &[
            "content-address integrity is checked against the committed failure store; no Python is invoked",
            "unrecorded fields are explicit null/unknown with a reason; established facts and predicted/derived consequences are labelled separately and no optimality is claimed",
            "unknown ids fail closed with not-found (exit 3); ambiguous prefixes fail closed with invalid-input (exit 2)",
            "--dependencies includes committed record dependencies, committed links, matched coverage rows, the target task ledger and frontier capability prerequisites (labelled established vs predicted)",
            "--branch-dump <path> reads a committed branch dump natively (bounded, deterministic, no Python) and adds structural residual bitval/carry-chain classification plus exact carry-column left-nullspace and row-combination verification; diagnostic only, not on the verdict path",
        ],
    },
    CommandHelp {
        name: "inspect",
        summary: "Read-only inspection of a run id, native certificate, claim, evidence-bundle manifest or task metadata; refuses unsupported target kinds.",
        usage: "tekmerion inspect [--kind auto|run|certificate|claim|evidence-bundle|task] <target> [options]",
        arguments: &["<target>: run id, certificate path, claim path, evidence-bundle manifest, or task id"],
        options: &[
            "--kind <auto|run|certificate|claim|evidence-bundle|task>",
            "--events",
            "--replay",
            "--format <human|json|ndjson>",
            "--json",
            "--ndjson",
            "--schema",
            "--summary",
            "--fields <a,b>",
            "--detail <compact|full>",
            "--max-output-bytes <N>",
            "--output <path>",
            "--since <seq|nms|ns>",
            "--artifact-ref",
            "--non-interactive",
            "--offline",
            "--reproducible",
            "--state-dir <dir>",
            "--repo <dir>",
            "--theme <default|monochrome|high-contrast>",
            "--tree <expanded|compact|collapsed>",
            "--tree-depth <1..8>",
            "--tree-expand <1..8>",
        ],
        related: &["runs", "verify", "check", "explain", "status"],
        alias_of: None,
        examples: &[
            "tekmerion inspect tests/fixtures/native/add_comm_8.cert --format json",
            "tekmerion inspect <run-id> --events --format json",
        ],
        notes: &[
            "run targets reuse `runs inspect` (tekmerion.run-inspect/1)",
            "certificate targets reuse refcheck::diagnose for a read-only stage/verdict report",
            "claim and evidence-bundle targets use the existing native parsers; inspect does not assess roles or issue a verification verdict",
            "unsupported file kinds are refused with error class unsupported (exit 5)",
        ],
    },
    CommandHelp {
        name: "status",
        summary: "Read-only summary of environment (doctor), local run state, verification history and committed coverage status.",
        usage: "tekmerion status [--format human|json] [--json] [--state-dir <dir>] [--repo <dir>]",
        arguments: &[],
        options: &[
            "--format <human|json>",
            "--json",
            "--ndjson",
            "--schema",
            "--summary",
            "--fields <a,b>",
            "--detail <compact|full>",
            "--max-output-bytes <N>",
            "--output <path>",
            "--artifact-ref",
            "--non-interactive",
            "--offline",
            "--reproducible",
            "--state-dir <dir>",
            "--repo <dir>",
            "--theme <default|monochrome|high-contrast>",
        ],
        related: &["doctor", "runs", "coverage", "capabilities"],
        alias_of: None,
        examples: &["tekmerion status --format json"],
        notes: &[
            "reuses doctor::doctor_json, the local run journal and the committed coverage ledgers",
            "fields that cannot be read are reported as available=false/unavailable instead of fabricated",
        ],
    },
    CommandHelp {
        name: "coverage",
        summary: "Coverage dashboard over the real 279/898 Axis A ledger with filters, arithmetic-family/obstruction grouping, ranked opportunities and HTML export.",
        usage: "tekmerion coverage [filters] [--group-by obstruction|arithmetic-family] [--opportunities] [--format human|json|ndjson] [--watch] [--html <path>]",
        arguments: &[],
        options: &[
            "--arch", "--family", "--op", "--status", "--solver", "--provenance", "--construction",
            "--search", "--rows", "--leverage", "--no-leverage", "--deps <capability>",
            "--group-by <obstruction|arithmetic-family>", "--opportunities",
            "--html <file>", "--watch", "--watch-interval-ms", "--watch-iterations",
            "--limit <N>", "--cursor <token>", "--summary", "--fields <a,b>",
            "--detail <compact|full>", "--max-output-bytes <N>", "--output <path>",
            "--artifact-ref", "--json", "--ndjson", "--schema",
            "--non-interactive", "--offline", "--reproducible",
            "--format <human|json|ndjson>", "--verbose",
        ],
        related: &["search", "status", "deps", "impact", "inspect"],
        alias_of: None,
        examples: &[
            "tekmerion coverage --arch x86 --status official_accepted --format json",
            "tekmerion coverage --group-by arithmetic-family --json",
            "tekmerion coverage --opportunities --json",
        ],
        notes: &[
            "unavailable facets (obstruction-class/method/cert-status filters) are refused with unsupported (exit 5)",
            "--group-by arithmetic-family maps coverage.csv op values through the documented VERBS mapping in src/bin/axis_a_families.rs and joins families.csv metadata where present; counts are computed over the matched rows",
            "--group-by obstruction uses committed failure/refusal classifications only; rows without a committed classification are reported as (ungrouped) with a reason (never fabricated)",
            "--opportunities ranks committed frontier leverage entries and explicitly states that opportunities may overlap and do not guarantee proof closure; optimality is never claimed",
        ],
    },
    CommandHelp {
        name: "impact",
        summary: "Read-only impact/counterfactual query for a capability, lemma, assumption, evidence bundle/certificate or claim, labelling established facts vs predicted consequences.",
        usage: "tekmerion impact <artifact> [--format human|json|ndjson] [--json]",
        arguments: &["<artifact>: capability id, lemma name, assumption id, evidence bundle/certificate/claim path or claim id"],
        options: &[
            "--format <human|json|ndjson>", "--json", "--ndjson", "--schema",
            "--summary", "--fields <a,b>", "--detail <compact|full>",
            "--max-output-bytes <N>", "--output <path>", "--artifact-ref",
            "--non-interactive", "--offline", "--reproducible", "--repo <dir>",
        ],
        related: &["deps", "explain", "coverage", "evidence", "inspect"],
        alias_of: None,
        examples: &[
            "tekmerion impact bound_derivation --json",
            "tekmerion impact research/evidence/x86.bignum_madd/MANIFEST.json --json",
            "tekmerion impact A1 --json",
        ],
        notes: &[
            "read-only: reuses committed dependency/evidence/coverage records; no checker is re-executed and no verdict or optimality is claimed",
            "established_dependencies are recorded facts in committed records; predicted_consequences are structural consequences of declared heuristic mappings and may overlap",
            "unavailable sections carry available=false and an explicit reason; nothing is fabricated",
            "coverage task ids are refused with unknown-operation (exit 4); use `tekmerion deps <task>` for task dependency exploration",
            "unknown artifacts fail closed with not-found (exit 3); ambiguous identifiers fail closed with invalid-input (exit 2)",
        ],
    },
    CommandHelp {
        name: "evidence",
        summary: "Portable evidence inspect/export: integrity, requirements, assumptions (or explicit unknown), provenance, dependencies, offline recheck status and payload or stable reference.",
        usage: "tekmerion evidence <inspect|export> <certificate-id-or-path> [options]",
        arguments: &["<certificate-id-or-path>: certificate path/stem, evidence-bundle manifest/directory/task id, or claim path/id"],
        options: &[
            "inspect", "export", "--format <human|json|ndjson>", "--json", "--ndjson", "--schema",
            "--summary", "--fields <a,b>", "--detail <compact|full>",
            "--max-output-bytes <N>", "--output <path>", "--artifact-ref",
            "--non-interactive", "--offline", "--reproducible", "--repo <dir>",
        ],
        related: &["check", "verify", "inspect", "impact"],
        alias_of: None,
        examples: &[
            "tekmerion evidence inspect tests/fixtures/native/add_comm_8.cert --json",
            "tekmerion evidence export tests/fixtures/native/add_comm_8.cert --json",
            "tekmerion check tests/fixtures/native/add_comm_8.cert --offline --format json",
        ],
        notes: &[
            "export embeds the payload (certificate text, manifest or claim JSON) below a 65,536-byte inline cap; larger payloads retain a content-addressed stable reference and are omitted by default",
            "never manufactures a verdict: verdict_issued is false and the document reports integrity plus whether the artifact can be rechecked offline with `tekmerion check <path> --offline`",
            "assumptions are reported explicitly as unknown when the artifact kind carries no assumption ledger",
            "unknown ids fail closed with not-found (exit 3); ambiguous ids fail closed with invalid-input (exit 2); unsupported artifact kinds are refused with unsupported (exit 5)",
        ],
    },
    CommandHelp {
        name: "runs",
        summary: "Inspect the local run journal: list | inspect | status | wait | events | explain | resume | replay | compare | stop | prune (run id, unique prefix, or deterministic latest/previous).",
        usage: "tekmerion runs <list|inspect|status|wait|events|explain|resume|replay|compare|stop|prune> [run-id|latest|previous] [options]",
        arguments: &["<run-id>: exact run id, unique prefix, or deterministic latest/previous"],
        options: &[
            "list", "inspect", "status", "wait", "events", "explain", "resume", "replay", "compare", "stop", "prune",
            "--timeout <ms|s>", "--critical-path", "--replay", "--events", "--retain <N>", "--max-bytes <bytes|K|M|G>", "--dry-run",
            "--format", "--json", "--ndjson", "--schema", "--summary", "--fields <a,b>",
            "--detail <compact|full>", "--max-output-bytes <N>", "--output <path>",
            "--limit <N>", "--cursor <token>", "--since <seq|elapsed|unix-ms>", "--artifact-ref",
            "--non-interactive", "--offline", "--reproducible",
            "--theme <default|monochrome|high-contrast>",
            "--tree <expanded|compact|collapsed>", "--tree-depth <1..8>", "--tree-expand <1..8>",
        ],
        related: &["diff", "inspect", "status", "verify"],
        alias_of: None,
        examples: &[
            "tekmerion runs inspect latest --events --format json",
            "tekmerion runs status latest --critical-path --json",
            "tekmerion runs wait latest --timeout 5s --json",
            "tekmerion runs events latest --since 3 --json",
            "tekmerion runs explain latest --critical-path --json",
        ],
        notes: &[
            "ambiguous run-id prefixes fail closed (no first-match resolution); latest/previous are deterministic by (started_unix_ms, run_id) and missing previous fails closed",
            "runs wait is bounded polling over the state directory and returns structured timeout/interrupted outcomes; it never blocks indefinitely",
            "runs explain reports phase timeline, obstructions/diagnostics, resources, verdict/guarantees and next actions from recorded events only; unavailable fields are explicit",
            "--critical-path adds a bounded JSON critical-path tree; unavailable dependency data is reported with a reason instead of inventing a path",
            "human tree presentation: --tree expanded|compact|collapsed and --tree-depth <1..8>/--tree-expand <1..8> change only the human tree (bounded to 128 nodes and depth 8); collapsed summaries state exact hidden counts and keep active/blocking/error/unknown nodes visible or named; --theme default|monochrome|high-contrast changes only TTY styling and emits zero ANSI escapes off-TTY/CI/NO_COLOR",
            "bounded retention: TEKMERION_RUN_RETENTION (max runs, default 128) and TEKMERION_RUN_RETENTION_BYTES (max total run bytes, default 256M); `runs prune [--retain N] [--max-bytes SIZE] [--dry-run]` applies it deterministically. Active (running/paused), newest and reuse-source runs are never pruned; a pruned/missing reuse source fails reuse closed with a reason",
            "journal completeness: status/inspect/explain/replay/events report journal_status complete|incomplete|truncated|missing-result|corrupt and meta_status; incomplete/corrupt journals are never authoritative evidence or a verified verdict, though available complete events are reconstructed with explicit warnings",
            "events include deterministic event_id derived from run_id+sequence; run-events returns next_sequence so incremental --since polls return only newer events without duplicate payloads",
        ],
    },
    CommandHelp {
        name: "diff",
        summary: "Read-only comparison: `diff --against <ref>` compares workspace evidence/certificate state against a git ref; `diff <run-id-a> <run-id-b>` is an exact alias of `runs compare`.",
        usage: "tekmerion diff --against <ref> [options] | tekmerion diff <run-id-a> <run-id-b> [options]",
        arguments: &["--against <ref> (diff mode) or <run-id-a> <run-id-b> (run-compare mode)"],
        options: &[
            "--against <ref>",
            "--format <human|json|ndjson>",
            "--json",
            "--ndjson",
            "--schema",
            "--summary",
            "--fields <a,b>",
            "--max-output-bytes <N>",
            "--output <path>",
            "--artifact-ref",
            "--non-interactive",
            "--offline",
            "--reproducible",
            "--state-dir <dir>",
            "--repo <dir>",
        ],
        related: &["runs", "inspect", "status", "impact"],
        alias_of: None,
        examples: &[
            "tekmerion diff --against HEAD --format json",
            "tekmerion diff <run-id-a> <run-id-b> --format json",
        ],
        notes: &[
            "`--against <ref>` is a real read-only comparison of workspace evidence/certificate state against the resolved git commit using git plumbing with --no-optional-locks; non-git directories fail closed (refused) and unknown refs fail closed (not-found)",
            "reports unaffected certificates/evidence, invalidated certificates/evidence, recheck-required items, new coverage obligations, certificate-size regressions, recorded memory regressions, proof/construction changes, dependency changes and newly introduced assumptions",
            "estimated re-verification range/time is reported only when derived from real local profile history (ProfileStore); otherwise available=false with a reason",
            "two run ids keep the existing run-compare behaviour and schema tekmerion.run-compare/1",
        ],
    },
    CommandHelp {
        name: "doctor",
        summary: "Python-free environment/toolchain/repo/schema/data/state-dir diagnostics.",
        usage: "tekmerion doctor [--format human|json] [--state-dir <dir>] [--repo <dir>]",
        arguments: &[],
        options: &["--format <human|json>", "--json", "--state-dir <dir>", "--repo <dir>"],
        related: &["status", "config", "capabilities"],
        alias_of: None,
        examples: &["tekmerion doctor --format json"],
        notes: &["exit codes: 0 all ok, 1 warnings, 2 failures"],
    },
    CommandHelp {
        name: "completion",
        summary: "Print a shell completion script for bash, zsh or fish.",
        usage: "tekmerion completion <bash|zsh|fish>",
        arguments: &["<shell>: bash | zsh | fish"],
        options: &[],
        related: &["completions", "help"],
        alias_of: None,
        examples: &["tekmerion completion bash"],
        notes: &["contextual candidates are supplied by the internal helper `tekmerion __complete` (see capabilities internal_commands)"],
    },
    CommandHelp {
        name: "completions",
        summary: "Alias of `completion`: print a shell completion script for bash, zsh or fish.",
        usage: "tekmerion completions <bash|zsh|fish>",
        arguments: &["<shell>: bash | zsh | fish"],
        options: &[],
        related: &["completion", "help"],
        alias_of: Some("completion"),
        examples: &["tekmerion completions bash"],
        notes: &["exact wrapper of `completion`"],
    },
    CommandHelp {
        name: "capabilities",
        summary: "List operations, flags, schemas, error classes, exit codes, domains, architectures, guarantees, limits, recovery options and trust boundary (native Rust; no Python).",
        usage: "tekmerion capabilities [--format json|human] [--json]",
        arguments: &[],
        options: &[
            "--format <json|human>",
            "--json",
            "--ndjson",
            "--schema",
            "--detail <compact|full>",
            "--max-output-bytes <N>",
            "--output <path>",
            "--non-interactive",
            "--offline",
            "--reproducible",
        ],
        related: &["schema", "help", "status", "search"],
        alias_of: None,
        examples: &["tekmerion capabilities --format json"],
        notes: &[
            "versioned integration manifest (tekmerion.capabilities-cli/1); existing keys are stable and extended additively",
            "authority keys stay truthful: python_invoked=false, network=false, presentation cannot change verdict",
        ],
    },
    CommandHelp {
        name: "search",
        summary: "Deterministic search over committed task ids, capability names, families, architectures and semantic classifications.",
        usage: "tekmerion search <query> [--limit N] [--format human|json]",
        arguments: &["<query>: task id fragment, capability name, family, architecture or classification"],
        options: &[
            "--limit <n>",
            "--cursor <token>",
            "--format <human|json>",
            "--json",
            "--ndjson",
            "--schema",
            "--summary",
            "--fields <a,b>",
            "--detail <compact|full>",
            "--max-output-bytes <N>",
            "--output <path>",
            "--artifact-ref",
            "--non-interactive",
            "--offline",
            "--reproducible",
            "--repo <dir>",
        ],
        related: &["coverage", "deps", "explain", "inspect", "status"],
        alias_of: None,
        examples: &[
            "tekmerion search arm.bignum_add.BIGNUM_ADD_CORRECT --format json",
            "tekmerion search semantic_decoding --limit 5",
            "tekmerion search x86 --format json",
        ],
        notes: &[
            "sources: research/axis-a/coverage.csv, coverage-lattice.csv, families.csv, coverage-frontier.json and committed command vocabularies",
            "results are classified exact/related and sorted deterministically; search never resolves a single target",
            "ambiguous target resolution fails closed (see resolution_policy in capabilities)",
        ],
    },
    CommandHelp {
        name: "schema",
        summary: "List committed schemas/*.json or show one schema by id or filename; unknown schemas fail closed with not-found.",
        usage: "tekmerion schema [list] | <id-or-filename> | --schema <id-or-filename> [--format human|json]",
        arguments: &["<id-or-filename>: schema $id (e.g. tekmerion.doctor/1) or file name (e.g. tekmerion.doctor.v1.json)"],
        options: &[
            "list",
            "--list",
            "--schema <id-or-filename>",
            "--format <human|json>",
            "--json",
            "--ndjson",
            "--detail <compact|full>",
            "--max-output-bytes <N>",
            "--output <path>",
            "--non-interactive",
            "--offline",
            "--reproducible",
        ],
        related: &["capabilities", "help", "doctor"],
        alias_of: None,
        examples: &[
            "tekmerion schema --format json",
            "tekmerion schema tekmerion.capabilities-cli.v1.json",
            "tekmerion schema tekmerion.doctor/1",
        ],
        notes: &["reads only committed schemas/*.json; unknown or traversal-like names return not-found (exit 3)"],
    },
    CommandHelp {
        name: "config",
        summary: "Show project-local config, named profiles and environment diagnostics.",
        usage: "tekmerion config show [--format human|json] [--config <path>] [--profile <name>]",
        arguments: &["show"],
        options: &["show", "--format <human|json>", "--config <path>", "--profile <name>"],
        related: &["status", "doctor"],
        alias_of: None,
        examples: &["tekmerion config show --format json"],
        notes: &[],
    },
    CommandHelp {
        name: "stats",
        summary: "Historical local run statistics from the state directory and execution profiles.",
        usage: "tekmerion stats [--format human|json] [--state-dir <dir>]",
        arguments: &[],
        options: &["--format <human|json>", "--state-dir <dir>"],
        related: &["status", "runs"],
        alias_of: None,
        examples: &["tekmerion stats --format json"],
        notes: &[],
    },
    CommandHelp {
        name: "diagnostics",
        summary: "Searchable diagnostics over committed failure records and the coverage ledger.",
        usage: "tekmerion diagnostics --search <text> [--limit <n>] [--format human|json]",
        arguments: &[],
        options: &[
            "--search <text>",
            "--limit <n>",
            "--cursor <token>",
            "--format <human|json>",
            "--json",
            "--ndjson",
            "--schema",
            "--summary",
            "--fields <a,b>",
            "--detail <compact|full>",
            "--max-output-bytes <N>",
            "--output <path>",
            "--artifact-ref",
            "--non-interactive",
            "--offline",
            "--reproducible",
        ],
        related: &["explain", "search", "inspect"],
        alias_of: None,
        examples: &["tekmerion diagnostics --search resource_exhaustion --format json"],
        notes: &[],
    },
    CommandHelp {
        name: "deps",
        summary: "Proof/capability dependency exploration for a task id or capability name.",
        usage: "tekmerion deps <task-id|capability> [--format human|json]",
        arguments: &["<task-id|capability>"],
        options: &["--format <human|json>"],
        related: &["search", "coverage", "inspect"],
        alias_of: None,
        examples: &["tekmerion deps bound_derivation --format json"],
        notes: &[],
    },
    CommandHelp {
        name: "bench",
        summary: "Measure observability instrumentation overhead on a real committed certificate workload.",
        usage: "tekmerion bench [--iterations <n>] [--fixture <path>] [--state-dir <dir>]",
        arguments: &[],
        options: &["--iterations <n>", "--state-dir <dir>", "--fixture <path>"],
        related: &["verify", "doctor"],
        alias_of: None,
        examples: &["tekmerion bench --iterations 2"],
        notes: &["reports real measured wall-clock numbers; no estimates"],
    },
    CommandHelp {
        name: "help",
        summary: "Show human help or machine-readable help (`help <command> --json`).",
        usage: "tekmerion help [command] [--json]",
        arguments: &["[command]: command or alias name"],
        options: &["--json", "--format <human|json>"],
        related: &["capabilities", "schema"],
        alias_of: None,
        examples: &["tekmerion help verify --json"],
        notes: &["human help is unchanged; --json emits schema tekmerion.help/1"],
    },
];

pub fn command_help(name: &str) -> Option<&'static CommandHelp> {
    COMMAND_HELP
        .iter()
        .find(|entry| entry.name.eq_ignore_ascii_case(name.trim()))
}

pub fn exit_codes_json() -> Json {
    let mut exit_codes = BTreeMap::new();
    for (name, code) in [
        ("ok", 0),
        ("verified", 0),
        ("disproved", 1),
        ("invalid-input", 2),
        ("not-found", 3),
        ("unknown-operation", 4),
        ("unsupported", 5),
        ("refused", 5),
        ("inconclusive", 6),
        ("interrupted", 7),
        ("resource-exhausted", 8),
        ("internal-error", 70),
    ] {
        exit_codes.insert(name.to_string(), Json::Num(code as f64));
    }
    Json::Obj(exit_codes)
}

/// Machine-readable help document for `tekmerion help [<command>] --json`.
fn diagnostic_codes_reference() -> Json {
    Json::object([
        (
            "schema",
            Json::Str(crate::tools::diagnostics::DIAGNOSTIC_CODES_SCHEMA.to_string()),
        ),
        (
            "count",
            Json::Num(crate::tools::diagnostics::CODES.len() as f64),
        ),
        (
            "note",
            Json::Str(
                "stable TKM-Exxxx/TKM-Oxxxx diagnostic codes; full table is in `tekmerion capabilities --json` under diagnostic_codes and schemas/tekmerion.diagnostic-codes.v1.json"
                    .to_string(),
            ),
        ),
    ])
}

pub fn help_json(topic: Option<&str>) -> Result<Json, StructuredError> {
    match topic {
        None => {
            let mut commands = Vec::new();
            for entry in COMMAND_HELP {
                let mut item = BTreeMap::new();
                item.insert("name".into(), Json::Str(entry.name.to_string()));
                item.insert("summary".into(), Json::Str(entry.summary.to_string()));
                item.insert("usage".into(), Json::Str(entry.usage.to_string()));
                item.insert(
                    "alias_of".into(),
                    entry
                        .alias_of
                        .map(|v| Json::Str(v.to_string()))
                        .unwrap_or(Json::Null),
                );
                commands.push(Json::Obj(item));
            }
            let mut map = BTreeMap::new();
            map.insert("schema".into(), Json::Str(HELP_SCHEMA.to_string()));
            map.insert("command".into(), Json::Null);
            map.insert("commands".into(), Json::Arr(commands));
            map.insert("exit_codes".into(), exit_codes_json());
            map.insert(
                "ai_contract".into(),
                crate::tools::cli_contract::ai_contract_json(),
            );
            map.insert(
                "outcome_taxonomy".into(),
                crate::tools::cli_contract::taxonomy_json(),
            );
            map.insert("diagnostic_codes".into(), diagnostic_codes_reference());
            map.insert(
                "related_commands".into(),
                Json::Arr(vec![
                    Json::Str("capabilities".to_string()),
                    Json::Str("schema".to_string()),
                ]),
            );
            Ok(Json::Obj(map))
        }
        Some(requested) => {
            let entry = command_help(requested).ok_or_else(|| {
                let mut error = StructuredError::new(
                    ErrorClass::NotFound,
                    format!("no help topic {requested:?}"),
                )
                .with_recovery("run `tekmerion help` for the public command list");
                if let Some(suggestion) = nearest_command(requested) {
                    error =
                        error.with_recovery(format!("did you mean `tekmerion help {suggestion}`?"));
                }
                error
            })?;
            let aliases: Vec<Json> = COMMAND_HELP
                .iter()
                .filter(|other| other.alias_of == Some(entry.name))
                .map(|other| Json::Str(other.name.to_string()))
                .collect();
            let mut map = BTreeMap::new();
            map.insert("schema".into(), Json::Str(HELP_SCHEMA.to_string()));
            map.insert("command".into(), Json::Str(entry.name.to_string()));
            map.insert("summary".into(), Json::Str(entry.summary.to_string()));
            map.insert("usage".into(), Json::Str(entry.usage.to_string()));
            map.insert(
                "arguments".into(),
                Json::Arr(
                    entry
                        .arguments
                        .iter()
                        .map(|a| Json::Str((*a).to_string()))
                        .collect(),
                ),
            );
            map.insert(
                "options".into(),
                Json::Arr(
                    entry
                        .options
                        .iter()
                        .map(|a| Json::Str((*a).to_string()))
                        .collect(),
                ),
            );
            map.insert("exit_codes".into(), exit_codes_json());
            map.insert(
                "ai_contract".into(),
                crate::tools::cli_contract::ai_contract_json(),
            );
            map.insert(
                "outcome_taxonomy".into(),
                crate::tools::cli_contract::taxonomy_json(),
            );
            map.insert("diagnostic_codes".into(), diagnostic_codes_reference());
            map.insert(
                "related_commands".into(),
                Json::Arr(
                    entry
                        .related
                        .iter()
                        .map(|r| Json::Str((*r).to_string()))
                        .collect(),
                ),
            );
            map.insert(
                "alias_of".into(),
                entry
                    .alias_of
                    .map(|v| Json::Str(v.to_string()))
                    .unwrap_or(Json::Null),
            );
            map.insert("aliases".into(), Json::Arr(aliases));
            map.insert(
                "examples".into(),
                Json::Arr(
                    entry
                        .examples
                        .iter()
                        .map(|e| Json::Str((*e).to_string()))
                        .collect(),
                ),
            );
            map.insert(
                "notes".into(),
                Json::Arr(
                    entry
                        .notes
                        .iter()
                        .map(|n| Json::Str((*n).to_string()))
                        .collect(),
                ),
            );
            Ok(Json::Obj(map))
        }
    }
}

fn nearest_command(input: &str) -> Option<&'static str> {
    let lower = input.to_ascii_lowercase();
    let mut best: Option<(usize, &'static str)> = None;
    for entry in COMMAND_HELP {
        let distance = levenshtein(&lower, &entry.name.to_ascii_lowercase());
        if distance <= 3 || distance * 3 <= lower.len().max(3) {
            match best {
                Some((best_distance, _)) if best_distance <= distance => {}
                _ => best = Some((distance, entry.name)),
            }
        }
    }
    best.map(|(_, name)| name)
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

// ---------------------------------------------------------------------------
// Ambiguous target resolution (fail closed)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTarget {
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolutionError {
    NotFound {
        query: String,
    },
    Ambiguous {
        query: String,
        candidates: Vec<String>,
    },
}

impl ResolutionError {
    pub fn to_structured_error(&self) -> StructuredError {
        match self {
            ResolutionError::NotFound { query } => StructuredError::new(
                ErrorClass::NotFound,
                format!("target {query:?} was not found"),
            )
            .with_recovery("run `tekmerion search <query>` to locate committed targets"),
            ResolutionError::Ambiguous { query, candidates } => StructuredError::new(
                ErrorClass::InvalidInput,
                format!(
                    "target {query:?} is ambiguous: {} distinct candidates matched",
                    candidates.len()
                ),
            )
            .with_recovery(format!(
                "pass an exact id; candidates: {}",
                candidates.join(", ")
            ))
            .with_detail(Json::Arr(
                candidates
                    .iter()
                    .cloned()
                    .map(Json::Str)
                    .collect::<Vec<_>>(),
            )),
        }
    }
}

/// Resolve a query against explicit `(kind, id)` candidates. Exact,
/// case-insensitive id equality is required. Multiple distinct candidates are
/// an error (`Ambiguous`) and are never silently reduced to one; duplicates of
/// the same `(kind, id)` pair collapse to one candidate.
pub fn resolve_unique_target<S: AsRef<str>>(
    candidates: &[(S, S)],
    query: &str,
) -> Result<ResolvedTarget, ResolutionError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(ResolutionError::NotFound {
            query: trimmed.to_string(),
        });
    }
    let mut distinct: BTreeSet<(String, String)> = BTreeSet::new();
    for (kind, id) in candidates {
        let kind_text = kind.as_ref().to_string();
        let id_text = id.as_ref().to_string();
        if id_text.eq_ignore_ascii_case(trimmed) {
            distinct.insert((kind_text, id_text));
        }
    }
    if distinct.is_empty() {
        return Err(ResolutionError::NotFound {
            query: trimmed.to_string(),
        });
    }
    if distinct.len() == 1 {
        let (kind, id) = distinct.into_iter().next().expect("length checked");
        return Ok(ResolvedTarget { kind, id });
    }
    Err(ResolutionError::Ambiguous {
        query: trimmed.to_string(),
        candidates: distinct
            .into_iter()
            .map(|(kind, id)| format!("{kind}:{id}"))
            .collect(),
    })
}

// ---------------------------------------------------------------------------
// Ambiguity policy / recovery text (shared with the capabilities manifest)
// ---------------------------------------------------------------------------

pub fn resolution_policy_json() -> Json {
    Json::object([
        (
            "ambiguous_behaviour",
            Json::Str("fail-closed".to_string()),
        ),
        (
            "helper",
            Json::Str("crate::tools::cli_discovery::resolve_unique_target".to_string()),
        ),
        (
            "behaviour",
            Json::Str(
                "exact case-insensitive id matches are required; multiple distinct (kind, id) candidates return an ambiguous error (invalid-input, exit 2) listing sorted candidates; there is no first-match fallback and prefixes are never resolved silently"
                    .to_string(),
            ),
        ),
        (
            "search",
            Json::Str(
                "search returns a deterministic ranked exact/related list and never resolves one target"
                    .to_string(),
            ),
        ),
        (
            "runs",
            Json::Str(
                "RunStore::resolve_run accepts exact ids or unique prefixes; ambiguous prefixes fail closed"
                    .to_string(),
            ),
        ),
        (
            "schema",
            Json::Str(
                "schema lookup matches committed schemas/*.json by exact filename or $id; multiple matches refuse; unknown names return not-found (exit 3)"
                    .to_string(),
            ),
        ),
    ])
}

pub fn internal_commands_json() -> Json {
    Json::Arr(vec![Json::object([
        ("name", Json::Str(HIDDEN_COMPLETION_COMMAND.to_string())),
        (
            "summary",
            Json::Str(
                "Hidden deterministic candidate helper used by generated shell completions"
                    .to_string(),
            ),
        ),
        (
            "usage",
            Json::Str(
                "tekmerion __complete <target|task|certificate|claim|arch|family|op|run|schema> [prefix] [--state-dir <dir>] [--repo <dir>]"
                    .to_string(),
            ),
        ),
        (
            "output",
            Json::Str(
                "one candidate per line, sorted, prefix-filtered, capped at 200; deterministic"
                    .to_string(),
            ),
        ),
        (
            "note",
            Json::Str(
                "internal completion plumbing; not part of the public command surface and never on the verdict path"
                    .to_string(),
            ),
        ),
    ])])
}

// ---------------------------------------------------------------------------
// Capabilities manifest extension
// ---------------------------------------------------------------------------

fn numeric_or_string(value: &str) -> Json {
    let trimmed = value.trim();
    if let Ok(number) = trimmed.parse::<i64>() {
        Json::Num(number as f64)
    } else {
        Json::Str(trimmed.to_string())
    }
}

fn string_to_count_map(map: &BTreeMap<String, u64>) -> Json {
    Json::Obj(
        map.iter()
            .map(|(key, value)| (key.clone(), Json::Num(*value as f64)))
            .collect(),
    )
}

fn load_families(repo: &Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    let path = repo.join("research/axis-a/families.csv");
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let table = coverage::parse_csv(&text)?;
    let Some(header) = table.first() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for row in table.iter().skip(1) {
        if row.len() == 1 && row[0].trim().is_empty() {
            continue;
        }
        if row.len() < header.len() {
            return Err(format!(
                "{} has {} fields in a row, expected {}",
                path.display(),
                row.len(),
                header.len()
            ));
        }
        let mut map = BTreeMap::new();
        for (index, column) in header.iter().enumerate() {
            // The committed families.csv leaves commas unquoted in the final
            // free-text rationale column on some rows; rejoin the tail so the
            // real committed data is read without losing text.
            let value = if index + 1 == header.len() && row.len() > header.len() {
                row[index..].join(",")
            } else {
                row[index].clone()
            };
            map.insert(column.clone(), value);
        }
        out.push(map);
    }
    Ok(out)
}

fn load_lattice(repo: &Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    coverage_lattice::read_rows(&repo.join("research/axis-a/coverage-lattice.csv"))
}

fn load_frontier(repo: &Path) -> Result<Json, String> {
    let path = repo.join(coverage::COVERAGE_FRONTIER);
    let bytes =
        fs::read(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    json::parse(&bytes).map_err(|error| format!("invalid JSON in {}: {error}", path.display()))
}

pub fn manifest_extension(repo_root: &Path) -> BTreeMap<String, Json> {
    let rows_result = coverage::load_rows(repo_root);
    let rows = rows_result.clone().unwrap_or_default();

    let mut arch_totals: BTreeMap<String, (u64, u64, u64)> = BTreeMap::new();
    let mut op_totals: BTreeMap<String, (u64, u64, u64)> = BTreeMap::new();
    let mut status_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut solver_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut provenance_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut construction_refs: BTreeSet<String> = BTreeSet::new();
    let mut coverage_family_counts: BTreeMap<String, (u64, u64, u64)> = BTreeMap::new();
    for row in &rows {
        let accepted = if row.status == "official_accepted" {
            1
        } else {
            0
        };
        let unsupported = if row.status == "unsupported" { 1 } else { 0 };
        let arch = arch_totals
            .entry(if row.arch.trim().is_empty() {
                "(unassigned)".to_string()
            } else {
                row.arch.trim().to_string()
            })
            .or_insert((0, 0, 0));
        arch.0 += 1;
        arch.1 += accepted;
        arch.2 += unsupported;
        let op = op_totals
            .entry(if row.op.trim().is_empty() {
                "(unassigned)".to_string()
            } else {
                row.op.trim().to_string()
            })
            .or_insert((0, 0, 0));
        op.0 += 1;
        op.1 += accepted;
        op.2 += unsupported;
        *status_counts
            .entry(if row.status.trim().is_empty() {
                "(unassigned)".to_string()
            } else {
                row.status.trim().to_string()
            })
            .or_insert(0) += 1;
        if !row.solver.trim().is_empty() {
            *solver_counts
                .entry(row.solver.trim().to_string())
                .or_insert(0) += 1;
        }
        if !row.provenance.trim().is_empty() {
            *provenance_counts
                .entry(row.provenance.trim().to_string())
                .or_insert(0) += 1;
        }
        if !row.construction.trim().is_empty() {
            construction_refs.insert(row.construction.trim().to_string());
        }
        if !row.family.trim().is_empty() {
            let family = coverage_family_counts
                .entry(row.family.trim().to_string())
                .or_insert((0, 0, 0));
            family.0 += 1;
            family.1 += accepted;
            family.2 += unsupported;
        }
    }

    // --- interface versions and compatibility ---
    let interface = Json::object([
        ("manifest_version", Json::Str(INTERFACE_MANIFEST_VERSION.to_string())),
        (
            "manifest_schema_path",
            Json::Str(CAPABILITIES_CLI_SCHEMA_PATH.to_string()),
        ),
        ("cli", Json::Str("tekmerion".to_string())),
        ("tool_version", Json::Str(TOOL_VERSION.to_string())),
        (
            "compatibility",
            Json::object([
                ("policy", Json::Str("additive-minor".to_string())),
                ("backward_compatible_with", Json::Arr(vec![Json::Str("1.2.0+rust-cli".to_string())])),
                ("breaking_changes", Json::Bool(false)),
                (
                    "unknown_fields",
                    Json::Str(
                        "consumers should ignore unknown fields; top-level capability documents validate against schemas/tekmerion.capabilities-result.v1.json"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "versions",
            Json::object([
                ("capabilities_schema", Json::Str(INTERFACE_MANIFEST_VERSION.to_string())),
                ("execution_event_schema", Json::Str("tekmerion.execution-event/1".to_string())),
                ("execution_event_schema_version", Json::Num(1.0)),
                ("completion_report_schema", Json::Str("tekmerion.completion-report/1".to_string())),
                ("completion_report_version", Json::Num(1.0)),
                ("help_schema", Json::Str(HELP_SCHEMA.to_string())),
                ("schema_list_schema", Json::Str(SCHEMA_LIST_SCHEMA.to_string())),
                ("search_schema", Json::Str(SEARCH_SCHEMA.to_string())),
                ("status_schema", Json::Str(STATUS_SCHEMA.to_string())),
                ("inspect_schema", Json::Str(INSPECT_SCHEMA.to_string())),
                (
                    "run_status_schema",
                    Json::Str(crate::tools::flight_recorder::RUN_STATUS_SCHEMA.to_string()),
                ),
                (
                    "run_wait_schema",
                    Json::Str(crate::tools::flight_recorder::RUN_WAIT_SCHEMA.to_string()),
                ),
                (
                    "run_events_schema",
                    Json::Str(crate::tools::flight_recorder::RUN_EVENTS_SCHEMA.to_string()),
                ),
                (
                    "run_explain_schema",
                    Json::Str(crate::tools::flight_recorder::RUN_EXPLAIN_SCHEMA.to_string()),
                ),
                (
                    "critical_path_schema",
                    Json::Str(crate::tools::flight_recorder::CRITICAL_PATH_SCHEMA.to_string()),
                ),
                (
                    "execution_reuse_schema",
                    Json::Str(crate::tools::flight_recorder::EXECUTION_REUSE_SCHEMA.to_string()),
                ),
                ("cli_error_schema", Json::Str("tekmerion.cli-error/1".to_string())),
                ("diagnostic_schema", Json::Str("tekmerion.diagnostic/1".to_string())),
                (
                    "diagnostic_codes_schema",
                    Json::Str("tekmerion.diagnostic-codes/1".to_string()),
                ),
                (
                    "obstruction_explanation_schema",
                    Json::Str("tekmerion.obstruction-explanation/1".to_string()),
                ),
                (
                    "run_prune_schema",
                    Json::Str(crate::tools::execution_event::RUN_PRUNE_SCHEMA.to_string()),
                ),
            ]),
        ),
    ]);

    // --- mathematical domains and operations (real committed ledgers only) ---
    let families = load_families(repo_root).unwrap_or_default();
    let mut family_items = Vec::new();
    let mut domain_counts: BTreeMap<String, u64> = BTreeMap::new();
    for family in &families {
        let name = family.get("family").cloned().unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let domain = name.split('/').next().unwrap_or("").to_string();
        if !domain.is_empty() {
            *domain_counts.entry(domain).or_insert(0) += 1;
        }
        let mut item = BTreeMap::new();
        item.insert("family".into(), Json::Str(name));
        for key in [
            "tier",
            "weight",
            "unsupported",
            "solved",
            "routines",
            "arms",
            "priority",
        ] {
            if let Some(value) = family.get(key) {
                item.insert(key.to_string(), numeric_or_string(value));
            }
        }
        item.insert(
            "rationale".into(),
            Json::Str(family.get("rationale").cloned().unwrap_or_default()),
        );
        family_items.push(Json::Obj(item));
    }
    let domain_counts_json = Json::Obj(
        domain_counts
            .iter()
            .map(|(key, value)| (key.clone(), Json::Num(*value as f64)))
            .collect(),
    );
    let op_items: Vec<Json> = op_totals
        .iter()
        .map(|(name, (total, accepted, unsupported))| {
            Json::object([
                ("op", Json::Str(name.clone())),
                ("total", Json::Num(*total as f64)),
                ("official_accepted", Json::Num(*accepted as f64)),
                ("unsupported", Json::Num(*unsupported as f64)),
            ])
        })
        .collect();
    let mut coverage_unavailable = vec![
        Json::object([
            ("facet", Json::Str("obstruction_class".to_string())),
            (
                "reason",
                Json::Str("not present in research/axis-a/coverage.csv or coverage-summary.json".to_string()),
            ),
        ]),
        Json::object([
            ("facet", Json::Str("proof_method".to_string())),
            (
                "reason",
                Json::Str("not present in coverage.csv columns (task,arch,op,family,status,solver,provenance,construction); provenance/construction are reported instead".to_string()),
            ),
        ]),
        Json::object([
            ("facet", Json::Str("certificate_status".to_string())),
            (
                "reason",
                Json::Str("not present in coverage.csv; certificate rows live in evidence-dimensions.csv / evidence bundles".to_string()),
            ),
        ]),
    ];
    coverage_unavailable.sort_by(|a, b| {
        a.get("facet")
            .and_then(Json::as_str)
            .cmp(&b.get("facet").and_then(Json::as_str))
    });
    let construction_prefixes: BTreeSet<String> = construction_refs
        .iter()
        .map(|value| value.split(':').next().unwrap_or("").to_string())
        .filter(|p| !p.is_empty())
        .collect();
    let frontier_capabilities: Vec<Json> = coverage_frontier::CAPABILITIES
        .iter()
        .map(|cap| {
            Json::object([
                ("id", Json::Str(cap.name.to_string())),
                (
                    "group",
                    Json::Str("coverage_frontier_capability".to_string()),
                ),
                ("order", Json::Num(cap.order as f64)),
                ("heuristic_cost", Json::Num(cap.cost as f64)),
                ("description", Json::Str(cap.description.to_string())),
            ])
        })
        .collect();
    let frontier_primitives: Vec<Json> = coverage_frontier::PRIMITIVES
        .iter()
        .map(|cap| {
            Json::object([
                ("id", Json::Str(cap.name.to_string())),
                (
                    "group",
                    Json::Str("coverage_frontier_primitive".to_string()),
                ),
                ("order", Json::Num(cap.order as f64)),
                ("heuristic_cost", Json::Num(cap.cost as f64)),
                ("description", Json::Str(cap.description.to_string())),
            ])
        })
        .collect();
    let lattice_vocabulary: Vec<Json> = coverage_lattice::VOCABULARY
        .iter()
        .map(|(name, effort, description)| {
            Json::object([
                ("id", Json::Str((*name).to_string())),
                (
                    "group",
                    Json::Str("coverage_lattice_vocabulary".to_string()),
                ),
                ("effort", Json::Num(*effort as f64)),
                ("description", Json::Str((*description).to_string())),
            ])
        })
        .collect();
    let mut lattice_caps: BTreeSet<String> = BTreeSet::new();
    if let Ok(lattice_rows) = load_lattice(repo_root) {
        for row in &lattice_rows {
            if let Some(caps) = row.get("required_capabilities") {
                for token in caps.split(';').filter(|t| !t.trim().is_empty()) {
                    lattice_caps.insert(token.trim().to_string());
                }
            }
        }
    }
    let mut domains = BTreeMap::new();
    match &rows_result {
        Ok(_) => {
            domains.insert("available".into(), Json::Bool(true));
            domains.insert(
                "source".into(),
                Json::Str(
                    "research/axis-a/coverage.csv + research/axis-a/families.csv + research/axis-a/coverage-lattice.csv"
                        .to_string(),
                ),
            );
            domains.insert(
                "coverage_ledger".into(),
                Json::object([
                    ("total", Json::Num(rows.len() as f64)),
                    (
                        "official_accepted",
                        Json::Num(
                            rows.iter()
                                .filter(|r| r.status == "official_accepted")
                                .count() as f64,
                        ),
                    ),
                    (
                        "unsupported",
                        Json::Num(rows.iter().filter(|r| r.status == "unsupported").count() as f64),
                    ),
                    ("status", string_to_count_map(&status_counts)),
                ]),
            );
            domains.insert(
                "mathematical_domains".into(),
                Json::object([
                    ("family_prefixes", domain_counts_json),
                    (
                        "families_source",
                        Json::Str("research/axis-a/families.csv".to_string()),
                    ),
                    ("families_count", Json::Num(family_items.len() as f64)),
                    ("families", Json::Arr(family_items)),
                    (
                        "coverage_family_labels_count",
                        Json::Num(coverage_family_counts.len() as f64),
                    ),
                ]),
            );
            domains.insert(
                "operations".into(),
                Json::object([
                    (
                        "source",
                        Json::Str("research/axis-a/coverage.csv".to_string()),
                    ),
                    ("count", Json::Num(op_items.len() as f64)),
                    ("items", Json::Arr(op_items)),
                ]),
            );
            domains.insert(
                "capabilities".into(),
                Json::object([
                    ("dependency_graph", Json::Arr(frontier_capabilities)),
                    ("primitives", Json::Arr(frontier_primitives)),
                    ("lattice_vocabulary", Json::Arr(lattice_vocabulary)),
                    (
                        "lattice_required_capabilities",
                        Json::Arr(
                            lattice_caps
                                .into_iter()
                                .map(Json::Str)
                                .collect::<Vec<_>>(),
                        ),
                    ),
                    (
                        "source",
                        Json::Str(
                            "src/tools/coverage_frontier.rs + src/tools/coverage_lattice.rs + research/axis-a/coverage-lattice.csv"
                                .to_string(),
                        ),
                    ),
                ]),
            );
            domains.insert(
                "semantic_classifications".into(),
                Json::object([
                    ("status", string_to_count_map(&status_counts)),
                    ("solver", string_to_count_map(&solver_counts)),
                    ("provenance", string_to_count_map(&provenance_counts)),
                    (
                        "construction_references_distinct",
                        Json::Num(construction_refs.len() as f64),
                    ),
                    (
                        "construction_reference_prefixes",
                        Json::Arr(
                            construction_prefixes
                                .iter()
                                .cloned()
                                .map(Json::Str)
                                .collect::<Vec<_>>(),
                        ),
                    ),
                    ("facets_unavailable", Json::Arr(coverage_unavailable)),
                ]),
            );
        }
        Err(error) => {
            domains.insert("available".into(), Json::Bool(false));
            domains.insert(
                "reason".into(),
                Json::Str(format!("coverage ledger unavailable: {error}")),
            );
            domains.insert(
                "operations".into(),
                Json::object([
                    (
                        "source",
                        Json::Str("research/axis-a/coverage.csv".to_string()),
                    ),
                    ("count", Json::Null),
                    ("items", Json::Arr(Vec::new())),
                ]),
            );
        }
    }

    // --- architectures and instruction-semantics availability ---
    let mut arch_items = Vec::new();
    for (arch, (total, accepted, unsupported)) in &arch_totals {
        let mut item = BTreeMap::new();
        item.insert("arch".into(), Json::Str(arch.clone()));
        item.insert("tasks".into(), Json::Num(*total as f64));
        item.insert("official_accepted".into(), Json::Num(*accepted as f64));
        item.insert("unsupported".into(), Json::Num(*unsupported as f64));
        item.insert(
            "instruction_semantics_availability".into(),
            Json::Str("unknown-in-cli".to_string()),
        );
        arch_items.push(Json::Obj(item));
    }
    let architectures = Json::object([
        ("available", Json::Bool(rows_result.is_ok())),
        (
            "source",
            Json::Str("research/axis-a/coverage.csv".to_string()),
        ),
        ("count", Json::Num(arch_items.len() as f64)),
        ("items", Json::Arr(arch_items)),
        (
            "instruction_semantics",
            Json::object([
                ("availability", Json::Str("unknown-in-cli".to_string())),
                ("bundled_in_cli", Json::Bool(false)),
                ("evaluated_by_cli", Json::Bool(false)),
                (
                    "models",
                    Json::object([
                        ("arm", Json::Str("arm/proofs/base.ml".to_string())),
                        ("x86", Json::Str("x86/proofs/base.ml".to_string())),
                    ]),
                ),
                (
                    "present_by_arch",
                    Json::object([("arm", Json::Null), ("x86", Json::Null)]),
                ),
                (
                    "detail",
                    Json::Str(
                        "ISA semantics are external HOL Light models referenced by src/tools/dropin.rs; the CLI does not open the protected .bench/s2n-bignum/*/proofs tree and cannot confirm model presence or digest"
                            .to_string(),
                    ),
                ),
            ]),
        ),
    ]);

    // --- construction methods ---
    let construction_records = fs::read_dir(repo_root.join("research/axis-a/construction-records"))
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| {
                    path.is_file()
                        && path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .is_some_and(|name| name.ends_with(".json") && name != "schema.json")
                })
                .count()
        })
        .unwrap_or(0);
    let construction_methods = Json::object([
        ("available", Json::Bool(rows_result.is_ok())),
        (
            "source",
            Json::Str("research/axis-a/coverage.csv + research/axis-a/construction-records".to_string()),
        ),
        ("provenance_labels", string_to_count_map(&provenance_counts)),
        ("solver_labels", string_to_count_map(&solver_counts)),
        (
            "construction_references_distinct",
            Json::Num(construction_refs.len() as f64),
        ),
        (
            "construction_reference_prefixes",
            Json::Arr(
                construction_prefixes
                    .iter()
                    .cloned()
                    .map(Json::Str)
                    .collect::<Vec<_>>(),
            ),
        ),
        (
            "committed_construction_records",
            Json::Num(construction_records as f64),
        ),
        (
            "note",
            Json::Str(
                "coverage.csv implies constructions through structural/ported/mixed provenance labels and receipt references; the CLI verifies or summarises committed records and never synthesises a construction"
                    .to_string(),
            ),
        ),
    ]);

    // --- verification methods ---
    let claim_kinds = |kinds: &[&'static str]| -> Json {
        Json::Arr(kinds.iter().map(|v| Json::Str((*v).to_string())).collect())
    };
    let verification_methods = Json::object([
        (
            "certificate",
            Json::object([
                ("target_kind", Json::Str("certificate".to_string())),
                ("engine", Json::Str("native-rust".to_string())),
                (
                    "authority",
                    Json::Str("crate::native::check / crate::native::lrat::check via refcheck::diagnose_with_control".to_string()),
                ),
                ("available", Json::Bool(true)),
                (
                    "stages",
                    Json::Arr(
                        refcheck::Stage::ALL
                            .iter()
                            .map(|stage| Json::Str(stage.name().to_string()))
                            .collect(),
                    ),
                ),
            ]),
        ),
        (
            "claim",
            Json::object([
                ("target_kind", Json::Str("claim".to_string())),
                ("engine", Json::Str("native-rust claim::load_claim + claim::assess_claim".to_string())),
                ("kinds_full", claim_kinds(claim_mod::NATIVE_FULL_KINDS)),
                ("kinds_partial", claim_kinds(claim_mod::NATIVE_PARTIAL_KINDS)),
                ("kinds_porting_blocked", claim_kinds(claim_mod::PORTING_BLOCKED_KINDS)),
                ("available", Json::Bool(true)),
            ]),
        ),
        (
            "task",
            Json::object([
                ("target_kind", Json::Str("task".to_string())),
                (
                    "engine",
                    Json::Str("committed-ledger metadata summary (coverage, artifact bindings, evidence, claims, failures)".to_string()),
                ),
                ("re_executes_checker", Json::Bool(false)),
                ("available", Json::Bool(true)),
            ]),
        ),
        (
            "evidence_bundle",
            Json::object([
                ("target_kind", Json::Str("evidence-bundle".to_string())),
                ("manifest_member_digest_check", Json::Bool(true)),
                (
                    "sealed_transcript_xz",
                    Json::Str("verify reports bundles containing sealed.transcript.xz as partial/porting-blocked; claim kind evidence_bundle uses the native evidence_bundle validator".to_string()),
                ),
                ("available", Json::Str("partial".to_string())),
            ]),
        ),
    ]);

    let resource_limits = Json::object([
        (
            "verification_budgets",
            Json::object([
                (
                    "mechanism",
                    Json::Str("cooperative /proc/self/status VmRSS + utime/stime sampling at 10 Hz with stage/role boundary checks; no RLIMIT_AS wrapper".to_string()),
                ),
                ("timeout", Json::Str("optional --timeout <ms|s>".to_string())),
                ("memory_limit", Json::Str("optional --memory-limit <bytes|K|M|G>".to_string())),
                ("cpu_limit", Json::Str("optional --cpu-limit <ms|s>".to_string())),
                ("event_queue_capacity", Json::Num(256.0)),
            ]),
        ),
        (
            "host_policy",
            Json::object([
                (
                    "proof_build_cap_default",
                    Json::Str("16G per process via tools/cap.sh (AGENTS.md 7a); not invoked by the CLI".to_string()),
                ),
                (
                    "host_memory_gate",
                    Json::Str("doctor reports >=48G available as the 3x gate for a 16G per-process cap".to_string()),
                ),
                ("minimum_free_disk_gb", Json::Num(3.0)),
                ("max_parallel_proof_builds", Json::Num(1.0)),
                ("network", Json::Bool(false)),
            ]),
        ),
        (
            "state",
            Json::object([
                ("default_state_dir", Json::Str(DEFAULT_STATE_DIR.to_string())),
                ("read_only_default", Json::Bool(true)),
                ("commit_evidence_blob_limit_bytes", Json::Num(8_388_608.0)),
            ]),
        ),
    ]);

    let guarantees = Json::Arr(vec![
        Json::object([
            ("id", Json::Str("native-rust".to_string())),
            ("statement", Json::Str("the CLI runs as native Rust and does not invoke Python or a network service".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("presentation-cannot-change-verdict".to_string())),
            ("statement", Json::Str("renderers, telemetry and discovery utilities are not on the verdict path; the certificate verdict is the independent native checker's result".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("read-only-default".to_string())),
            ("statement", Json::Str("discovery commands (capabilities/schema/help/search/status/inspect/diff/coverage/doctor) only read committed data and the local state directory".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("deterministic-discovery".to_string())),
            ("statement", Json::Str("schema listing, search results and completion candidates are sorted deterministically from committed ledgers".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("fail-closed-resolution".to_string())),
            ("statement", Json::Str("ambiguous target resolution and unknown schemas fail with a stable error code instead of guessing".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("no-fabricated-data".to_string())),
            ("statement", Json::Str("unavailable measurements, semantics and facets are reported as unavailable/null with a reason".to_string())),
        ]),
    ]);

    let limitations = Json::Arr(vec![
        Json::object([
            ("id", Json::Str("coverage-facets-unavailable".to_string())),
            ("statement", Json::Str("obstruction_class, proof_method and certificate_status facets are not present in research/axis-a/coverage.csv; requesting them is refused with unsupported (exit 5)".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("instruction-semantics-external".to_string())),
            ("statement", Json::Str("ISA semantics availability is unknown-in-cli: the external HOL Light models are not bundled or inspected by this CLI".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("diff-scope".to_string())),
            ("statement", Json::Str("diff is a minimal run-to-run comparison (verify::compare_runs_json); certificate/artifact diff and impact analysis are deferred to T11.133.9".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("impact-unimplemented".to_string())),
            ("statement", Json::Str("impact is not a public command in this release; unknown commands fail with unknown-operation (exit 4)".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("inspect-scope".to_string())),
            ("statement", Json::Str("inspect covers run ids, native certificates, tekmerion.claim/1 documents, tekmerion.evidence-bundle/1 manifests and task metadata; other artifact kinds are refused with unsupported (exit 5)".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("evidence-bundle-transcript".to_string())),
            ("statement", Json::Str("verify reports evidence bundles containing sealed.transcript.xz as partial/porting-blocked; no xz transcript verdict is claimed by that path".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("search-sources".to_string())),
            ("statement", Json::Str("search covers committed coverage/lattice/families/frontier ledgers and committed vocabulary only; it is not a live theorem search".to_string())),
        ]),
        Json::object([
            ("id", Json::Str("no-live-reasoning-service".to_string())),
            ("statement", Json::Str("capabilities/schema/search/status/inspect do not perform live mathematical reasoning or construction".to_string())),
        ]),
    ]);

    let recovery = Json::object([
        (
            "error_classes",
            Json::object([
                (
                    "invalid-input",
                    Json::object([
                        ("exit_code", Json::Num(2.0)),
                        ("recovery", Json::Str("fix the arguments; run `tekmerion help <command> --json` for usage, options and related commands".to_string())),
                    ]),
                ),
                (
                    "not-found",
                    Json::object([
                        ("exit_code", Json::Num(3.0)),
                        ("recovery", Json::Str("check --repo/path; use `tekmerion search <query>`, `tekmerion schema`, or `tekmerion runs list`".to_string())),
                    ]),
                ),
                (
                    "unknown-operation",
                    Json::object([
                        ("exit_code", Json::Num(4.0)),
                        ("recovery", Json::Str("run `tekmerion help` or `tekmerion capabilities --format json`; unknown commands are never silently mapped".to_string())),
                    ]),
                ),
                (
                    "unsupported",
                    Json::object([
                        ("exit_code", Json::Num(5.0)),
                        ("recovery", Json::Str("read limitations/recovery in `tekmerion capabilities --format json`; request only supported facets/kinds".to_string())),
                    ]),
                ),
                (
                    "refused",
                    Json::object([
                        ("exit_code", Json::Num(5.0)),
                        ("recovery", Json::Str("inspect the structured error message and detail; fix permissions or path confinement".to_string())),
                    ]),
                ),
                (
                    "inconclusive",
                    Json::object([
                        ("exit_code", Json::Num(6.0)),
                        ("recovery", Json::Str("inspect verdict_reason, residual and defeaters with `tekmerion inspect <run-id>` or `tekmerion runs inspect <run-id>`".to_string())),
                    ]),
                ),
                (
                    "interrupted",
                    Json::object([
                        ("exit_code", Json::Num(7.0)),
                        ("recovery", Json::Str("resume with `tekmerion runs resume <run-id>` or replay with `tekmerion runs replay <run-id>`".to_string())),
                    ]),
                ),
                (
                    "resource-exhausted",
                    Json::object([
                        ("exit_code", Json::Num(8.0)),
                        ("recovery", Json::Str("raise or remove the cooperative --timeout/--memory-limit/--cpu-limit budget and re-run; check `tekmerion doctor` host memory".to_string())),
                    ]),
                ),
                (
                    "internal",
                    Json::object([
                        ("exit_code", Json::Num(70.0)),
                        ("recovery", Json::Str("run `tekmerion doctor --format json` and preserve the structured error message".to_string())),
                    ]),
                ),
            ]),
        ),
        (
            "operations",
            Json::Arr(vec![
                Json::object([
                    ("command", Json::Str("help".to_string())),
                    ("syntax", Json::Str("tekmerion help [command] [--json]".to_string())),
                ]),
                Json::object([
                    ("command", Json::Str("search".to_string())),
                    ("syntax", Json::Str("tekmerion search <query> [--limit N] [--format json]".to_string())),
                ]),
                Json::object([
                    ("command", Json::Str("schema".to_string())),
                    ("syntax", Json::Str("tekmerion schema [list] | <id-or-filename>".to_string())),
                ]),
                Json::object([
                    ("command", Json::Str("status".to_string())),
                    ("syntax", Json::Str("tekmerion status --format json".to_string())),
                ]),
                Json::object([
                    ("command", Json::Str("inspect".to_string())),
                    ("syntax", Json::Str("tekmerion inspect <target> --format json".to_string())),
                ]),
                Json::object([
                    ("command", Json::Str("runs list".to_string())),
                    ("syntax", Json::Str("tekmerion runs list --format json".to_string())),
                ]),
                Json::object([
                    ("command", Json::Str("doctor".to_string())),
                    ("syntax", Json::Str("tekmerion doctor --format json".to_string())),
                ]),
            ]),
        ),
    ]);

    let next_actions = Json::Arr(vec![
        Json::object([
            ("when", Json::Str("unknown command or option".to_string())),
            (
                "action",
                Json::Str("read machine-readable help or capabilities".to_string()),
            ),
            (
                "command",
                Json::Str("tekmerion help <command> --json".to_string()),
            ),
        ]),
        Json::object([
            (
                "when",
                Json::Str(
                    "locate a task, capability, family, architecture or classification".to_string(),
                ),
            ),
            (
                "action",
                Json::Str("search committed ledgers deterministically".to_string()),
            ),
            (
                "command",
                Json::Str("tekmerion search <query> --format json".to_string()),
            ),
        ]),
        Json::object([
            (
                "when",
                Json::Str("find or inspect a committed schema".to_string()),
            ),
            (
                "action",
                Json::Str("list or show schemas/*.json".to_string()),
            ),
            (
                "command",
                Json::Str("tekmerion schema [id-or-filename]".to_string()),
            ),
        ]),
        Json::object([
            (
                "when",
                Json::Str("check a certificate, claim, task or evidence bundle".to_string()),
            ),
            (
                "action",
                Json::Str("run the authoritative verification path".to_string()),
            ),
            (
                "command",
                Json::Str("tekmerion check <target> --format json".to_string()),
            ),
        ]),
        Json::object([
            (
                "when",
                Json::Str(
                    "summarize environment, state, verification history and coverage".to_string(),
                ),
            ),
            (
                "action",
                Json::Str("read the combined status summary".to_string()),
            ),
            (
                "command",
                Json::Str("tekmerion status --format json".to_string()),
            ),
        ]),
        Json::object([
            (
                "when",
                Json::Str("inspect a run id or artifact read-only".to_string()),
            ),
            (
                "action",
                Json::Str("inspect run journal or parsed artifact metadata".to_string()),
            ),
            (
                "command",
                Json::Str("tekmerion inspect <target> --format json".to_string()),
            ),
        ]),
    ]);

    let mut extension = BTreeMap::new();
    extension.insert("interface".into(), interface);
    extension.insert("domains".into(), Json::Obj(domains));
    extension.insert("architectures".into(), architectures);
    extension.insert("construction_methods".into(), construction_methods);
    extension.insert("verification_methods".into(), verification_methods);
    extension.insert("resource_limits".into(), resource_limits);
    extension.insert("guarantees".into(), guarantees);
    extension.insert("limitations".into(), limitations);
    extension.insert("recovery".into(), recovery);
    extension.insert("next_actions".into(), next_actions);
    extension.insert("resolution_policy".into(), resolution_policy_json());
    extension.insert("internal_commands".into(), internal_commands_json());
    extension
}

// ---------------------------------------------------------------------------
// Schema listing / lookup
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaLookupError {
    Invalid(String),
    NotFound(String),
    Internal(String),
}

impl SchemaLookupError {
    pub fn to_structured_error(&self) -> StructuredError {
        match self {
            SchemaLookupError::Invalid(message) => {
                StructuredError::new(ErrorClass::InvalidInput, message.clone()).with_recovery(
                    "run `tekmerion schema --format json` for committed schema ids and filenames",
                )
            }
            SchemaLookupError::NotFound(message) => {
                StructuredError::new(ErrorClass::NotFound, message.clone()).with_recovery(
                    "run `tekmerion schema --format json` for committed schema ids and filenames",
                )
            }
            SchemaLookupError::Internal(message) => {
                StructuredError::new(ErrorClass::Internal, message.clone())
                    .with_recovery("run from the repository root or pass --repo <repo>")
            }
        }
    }
}

pub fn schema_list_json(repo: &Path) -> Result<Json, SchemaLookupError> {
    let dir = repo.join(SCHEMAS_DIR);
    let entries = fs::read_dir(&dir).map_err(|error| {
        SchemaLookupError::Internal(format!("cannot read {}: {error}", dir.display()))
    })?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext == "json")
        })
        .collect();
    files.sort();
    let mut items = Vec::new();
    for path in files {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string();
        let bytes = fs::read(&path).map_err(|error| {
            SchemaLookupError::Internal(format!("cannot read {}: {error}", path.display()))
        })?;
        let parsed = json::parse(&bytes);
        let valid = parsed.is_ok();
        let parse_error = match &parsed {
            Ok(_) => Json::Null,
            Err(error) => Json::Str(error.clone()),
        };
        let id = parsed
            .as_ref()
            .ok()
            .and_then(|value| value.get("$id"))
            .and_then(Json::as_str)
            .map(|value| Json::Str(value.to_string()))
            .unwrap_or(Json::Null);
        let title = parsed
            .as_ref()
            .ok()
            .and_then(|value| value.get("title"))
            .and_then(Json::as_str)
            .map(|value| Json::Str(value.to_string()))
            .unwrap_or(Json::Null);
        let mut item = BTreeMap::new();
        item.insert("filename".into(), Json::Str(filename.clone()));
        item.insert(
            "path".into(),
            Json::Str(format!("{SCHEMAS_DIR}/{filename}")),
        );
        item.insert("id".into(), id);
        item.insert("title".into(), title);
        item.insert("bytes".into(), Json::Num(bytes.len() as f64));
        item.insert("valid_json".into(), Json::Bool(valid));
        item.insert("parse_error".into(), parse_error);
        item.insert("sha256".into(), Json::Str(sha256::hex(&bytes)));
        items.push(Json::Obj(item));
    }
    Ok(Json::object([
        ("schema", Json::Str(SCHEMA_LIST_SCHEMA.to_string())),
        ("source", Json::Str(format!("{SCHEMAS_DIR}/*.json"))),
        ("count", Json::Num(items.len() as f64)),
        ("schemas", Json::Arr(items)),
    ]))
}

pub fn render_schema_list_human(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "schemas: {} committed file(s) under {}/ (read-only)\n",
        doc.get("count")
            .map(coverage::json_display)
            .unwrap_or_else(|| "?".to_string()),
        SCHEMAS_DIR
    ));
    if let Some(Json::Arr(items)) = doc.get("schemas") {
        for item in items {
            out.push_str(&format!(
                "  {}  id={}  bytes={}  valid={}\n",
                item.get("filename").and_then(Json::as_str).unwrap_or("?"),
                item.get("id").and_then(Json::as_str).unwrap_or("(no $id)"),
                item.get("bytes")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string()),
                item.get("valid_json")
                    .and_then(Json::as_bool)
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".to_string())
            ));
        }
    }
    out
}

pub fn show_schema_json(repo: &Path, spec: &str) -> Result<Json, SchemaLookupError> {
    let requested = spec.trim();
    if requested.is_empty() {
        return Err(SchemaLookupError::Invalid(
            "schema requires a non-empty id or filename".to_string(),
        ));
    }
    let dir = repo.join(SCHEMAS_DIR);
    let entries = fs::read_dir(&dir).map_err(|error| {
        SchemaLookupError::Internal(format!("cannot read {}: {error}", dir.display()))
    })?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext == "json")
        })
        .collect();
    files.sort();
    let mut matches: Vec<(String, Json)> = Vec::new();
    for path in files {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string();
        let bytes = fs::read(&path).map_err(|error| {
            SchemaLookupError::Internal(format!("cannot read {}: {error}", path.display()))
        })?;
        let parsed = match json::parse(&bytes) {
            Ok(value) => value,
            Err(error) => {
                if filename == requested {
                    return Err(SchemaLookupError::Invalid(format!(
                        "schema file {filename:?} is not valid strict JSON: {error}"
                    )));
                }
                continue;
            }
        };
        let id = parsed.get("$id").and_then(Json::as_str).unwrap_or("");
        if filename == requested || id == requested {
            matches.push((filename, parsed));
        }
    }
    match matches.len() {
        0 => Err(SchemaLookupError::NotFound(format!(
            "schema {requested:?} was not found under {SCHEMAS_DIR}/*.json (match by exact filename or $id)"
        ))),
        1 => Ok(matches.into_iter().next().expect("length checked").1),
        _ => Err(SchemaLookupError::Invalid(format!(
            "schema lookup {requested:?} matched {} distinct files: {}",
            matches.len(),
            matches
                .iter()
                .map(|(name, _)| name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

// ---------------------------------------------------------------------------
// Search over committed ledgers
// ---------------------------------------------------------------------------

struct SearchEntity {
    kind: &'static str,
    id: String,
    aliases: Vec<String>,
    text: String,
    details: BTreeMap<String, Json>,
}

fn push_entity(map: &mut BTreeMap<(&'static str, String), SearchEntity>, entity: SearchEntity) {
    map.entry((entity.kind, entity.id.clone()))
        .and_modify(|existing| {
            for alias in &entity.aliases {
                if !existing.aliases.contains(alias) {
                    existing.aliases.push(alias.clone());
                }
            }
            existing.aliases.sort();
            existing.text.push(' ');
            existing.text.push_str(&entity.text);
            for (key, value) in &entity.details {
                existing.details.insert(key.clone(), value.clone());
            }
        })
        .or_insert(entity);
}

fn normalize_search_identity(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn search_query_tokens(query: &str) -> Vec<String> {
    query
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| token.to_ascii_lowercase())
        .collect()
}

/// Small documented synonym map for deterministic mathematical search. It never
/// performs semantic invention: every synonym is a spelling or common term for
/// an operation already present in the committed coverage vocabulary.
fn search_token_synonyms(token: &str) -> Vec<String> {
    let base = vec![token.to_string()];
    match token {
        "montgomery" => vec![
            "montgomery".to_string(),
            "mont".to_string(),
            "montmul".to_string(),
        ],
        "multiplication" | "multiply" | "multiplying" => vec![
            "multiplication".to_string(),
            "multiply".to_string(),
            "mul".to_string(),
            "muladd".to_string(),
        ],
        "addition" | "add" => vec!["add".to_string(), "addition".to_string()],
        "squaring" | "square" => vec![
            "sqr".to_string(),
            "square".to_string(),
            "squaring".to_string(),
        ],
        "reduction" | "reduce" | "modular" => vec![
            "mod".to_string(),
            "reduce".to_string(),
            "reduction".to_string(),
            "modular".to_string(),
        ],
        _ => base,
    }
}

pub fn search_json(repo: &Path, query: &str, limit: usize) -> Result<Json, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err("empty search query".to_string());
    }
    let rows = coverage::load_rows(repo)?;
    let mut entities: BTreeMap<(&'static str, String), SearchEntity> = BTreeMap::new();
    let mut sources: Vec<Json> = vec![Json::Str("research/axis-a/coverage.csv".to_string())];
    let mut unavailable_sources: Vec<Json> = Vec::new();

    // Task entities + per-architecture/op/family/classification aggregates.
    let mut arch_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut op_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut family_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut status_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut solver_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut provenance_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut construction_counts: BTreeMap<String, u64> = BTreeMap::new();
    for row in &rows {
        let text = format!(
            "{} {} {} {} {} {} {} {}",
            row.task,
            row.arch,
            row.op,
            row.family,
            row.status,
            row.solver,
            row.provenance,
            row.construction
        )
        .to_ascii_lowercase();
        let mut details = BTreeMap::new();
        details.insert("arch".into(), Json::Str(row.arch.clone()));
        details.insert("op".into(), Json::Str(row.op.clone()));
        details.insert("family".into(), Json::Str(row.family.clone()));
        details.insert("status".into(), Json::Str(row.status.clone()));
        details.insert("solver".into(), Json::Str(row.solver.clone()));
        details.insert("provenance".into(), Json::Str(row.provenance.clone()));
        details.insert("construction".into(), Json::Str(row.construction.clone()));
        push_entity(
            &mut entities,
            SearchEntity {
                kind: "task",
                id: row.task.clone(),
                aliases: Vec::new(),
                text,
                details,
            },
        );
        if !row.arch.trim().is_empty() {
            *arch_counts.entry(row.arch.trim().to_string()).or_insert(0) += 1;
        }
        if !row.op.trim().is_empty() {
            *op_counts.entry(row.op.trim().to_string()).or_insert(0) += 1;
        }
        if !row.family.trim().is_empty() {
            *family_counts
                .entry(row.family.trim().to_string())
                .or_insert(0) += 1;
        }
        if !row.status.trim().is_empty() {
            *status_counts
                .entry(row.status.trim().to_string())
                .or_insert(0) += 1;
        }
        if !row.solver.trim().is_empty() {
            *solver_counts
                .entry(row.solver.trim().to_string())
                .or_insert(0) += 1;
        }
        if !row.provenance.trim().is_empty() {
            *provenance_counts
                .entry(row.provenance.trim().to_string())
                .or_insert(0) += 1;
        }
        if !row.construction.trim().is_empty() {
            *construction_counts
                .entry(row.construction.trim().to_string())
                .or_insert(0) += 1;
        }
    }

    // Architectures with real code-defined alias variants.
    for (arch, count) in &arch_counts {
        let mut aliases = vec![arch.to_ascii_lowercase()];
        match arch.to_ascii_lowercase().as_str() {
            "arm" => aliases.extend(["aarch64".to_string(), "arm64".to_string()]),
            "x86" => aliases.extend(["x86_64".to_string(), "x86-64".to_string()]),
            _ => {}
        }
        aliases.sort();
        aliases.dedup();
        push_entity(
            &mut entities,
            SearchEntity {
                kind: "architecture",
                id: arch.clone(),
                aliases,
                text: arch.to_ascii_lowercase(),
                details: BTreeMap::from([("tasks".to_string(), Json::Num(*count as f64))]),
            },
        );
    }

    for (op, count) in &op_counts {
        push_entity(
            &mut entities,
            SearchEntity {
                kind: "operation",
                id: op.clone(),
                aliases: Vec::new(),
                text: op.to_ascii_lowercase(),
                details: BTreeMap::from([
                    (
                        "source".to_string(),
                        Json::Str("research/axis-a/coverage.csv".to_string()),
                    ),
                    ("tasks".to_string(), Json::Num(*count as f64)),
                ]),
            },
        );
    }

    for (family, count) in &family_counts {
        push_entity(
            &mut entities,
            SearchEntity {
                kind: "family",
                id: family.clone(),
                aliases: Vec::new(),
                text: family.to_ascii_lowercase(),
                details: BTreeMap::from([
                    (
                        "source".to_string(),
                        Json::Str("research/axis-a/coverage.csv".to_string()),
                    ),
                    ("tasks".to_string(), Json::Num(*count as f64)),
                ]),
            },
        );
    }

    let mut classification = |column: &str, map: &BTreeMap<String, u64>| {
        for (value, count) in map {
            let id = format!("{column}:{value}");
            let mut details = BTreeMap::new();
            details.insert("column".into(), Json::Str(column.to_string()));
            details.insert("value".into(), Json::Str(value.clone()));
            details.insert("tasks".into(), Json::Num(*count as f64));
            push_entity(
                &mut entities,
                SearchEntity {
                    kind: "classification",
                    id,
                    aliases: vec![value.to_ascii_lowercase()],
                    text: value.to_ascii_lowercase(),
                    details,
                },
            );
        }
    };
    classification("status", &status_counts);
    classification("solver", &solver_counts);
    classification("provenance", &provenance_counts);
    classification("construction", &construction_counts);

    // Families from families.csv (mathematical families with tier/rationale).
    match load_families(repo) {
        Ok(families) => {
            sources.push(Json::Str("research/axis-a/families.csv".to_string()));
            let mut domain_counts: BTreeMap<String, u64> = BTreeMap::new();
            for family in &families {
                let name = family.get("family").cloned().unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                if let Some(domain) = name.split('/').next().filter(|d| !d.is_empty()) {
                    *domain_counts.entry(domain.to_string()).or_insert(0) += 1;
                }
                let mut details = BTreeMap::new();
                details.insert(
                    "source".into(),
                    Json::Str("research/axis-a/families.csv".to_string()),
                );
                for key in [
                    "tier",
                    "weight",
                    "unsupported",
                    "solved",
                    "routines",
                    "arms",
                    "priority",
                ] {
                    if let Some(value) = family.get(key) {
                        details.insert(key.to_string(), numeric_or_string(value));
                    }
                }
                let rationale = family.get("rationale").cloned().unwrap_or_default();
                details.insert("rationale".into(), Json::Str(rationale.clone()));
                let aliases = vec![
                    name.to_ascii_lowercase(),
                    name.replace('/', "-").to_ascii_lowercase(),
                    name.replace('/', " ").to_ascii_lowercase(),
                ];
                let text = format!("{} {}", name, rationale).to_ascii_lowercase();
                push_entity(
                    &mut entities,
                    SearchEntity {
                        kind: "family",
                        id: name,
                        aliases,
                        text,
                        details,
                    },
                );
            }
            for (domain, count) in domain_counts {
                push_entity(
                    &mut entities,
                    SearchEntity {
                        kind: "domain",
                        id: domain.clone(),
                        aliases: Vec::new(),
                        text: domain.to_ascii_lowercase(),
                        details: BTreeMap::from([
                            (
                                "source".to_string(),
                                Json::Str("research/axis-a/families.csv".to_string()),
                            ),
                            ("families".to_string(), Json::Num(count as f64)),
                        ]),
                    },
                );
            }
        }
        Err(error) => unavailable_sources.push(Json::object([
            (
                "path",
                Json::Str("research/axis-a/families.csv".to_string()),
            ),
            ("reason", Json::Str(error)),
        ])),
    }

    // Coverage lattice required capabilities / blocked_by tokens.
    match load_lattice(repo) {
        Ok(lattice) => {
            sources.push(Json::Str(
                "research/axis-a/coverage-lattice.csv".to_string(),
            ));
            let mut cap_counts: BTreeMap<String, u64> = BTreeMap::new();
            for row in &lattice {
                if let Some(caps) = row.get("required_capabilities") {
                    for token in caps.split(';').filter(|t| !t.trim().is_empty()) {
                        *cap_counts.entry(token.trim().to_string()).or_insert(0) += 1;
                    }
                }
            }
            for (cap, count) in cap_counts {
                let aliases = vec![
                    cap.to_ascii_lowercase(),
                    cap.replace('-', "_").to_ascii_lowercase(),
                    cap.replace('-', " ").to_ascii_lowercase(),
                ];
                push_entity(
                    &mut entities,
                    SearchEntity {
                        kind: "capability",
                        id: cap.clone(),
                        aliases,
                        text: cap.to_ascii_lowercase(),
                        details: BTreeMap::from([
                            (
                                "source".to_string(),
                                Json::Str("research/axis-a/coverage-lattice.csv".to_string()),
                            ),
                            ("unsupported_tasks".to_string(), Json::Num(count as f64)),
                        ]),
                    },
                );
            }
        }
        Err(error) => unavailable_sources.push(Json::object([
            (
                "path",
                Json::Str("research/axis-a/coverage-lattice.csv".to_string()),
            ),
            ("reason", Json::Str(error)),
        ])),
    }

    // Committed capability vocabularies (frontier graph + lattice vocabulary).
    for cap in coverage_frontier::CAPABILITIES.iter() {
        let aliases = vec![
            cap.name.to_ascii_lowercase(),
            cap.name.replace('_', "-"),
            cap.name.replace('_', " "),
        ];
        push_entity(
            &mut entities,
            SearchEntity {
                kind: "capability",
                id: cap.name.to_string(),
                aliases,
                text: format!("{} {}", cap.name, cap.description).to_ascii_lowercase(),
                details: BTreeMap::from([
                    (
                        "source".to_string(),
                        Json::Str("src/tools/coverage_frontier.rs".to_string()),
                    ),
                    (
                        "group".to_string(),
                        Json::Str("coverage_frontier_capability".to_string()),
                    ),
                    (
                        "description".to_string(),
                        Json::Str(cap.description.to_string()),
                    ),
                    ("order".to_string(), Json::Num(cap.order as f64)),
                    ("heuristic_cost".to_string(), Json::Num(cap.cost as f64)),
                ]),
            },
        );
    }
    for cap in coverage_frontier::PRIMITIVES.iter() {
        let aliases = vec![
            cap.name.to_ascii_lowercase(),
            cap.name.replace('_', "-"),
            cap.name.replace('_', " "),
        ];
        push_entity(
            &mut entities,
            SearchEntity {
                kind: "capability",
                id: cap.name.to_string(),
                aliases,
                text: format!("{} {}", cap.name, cap.description).to_ascii_lowercase(),
                details: BTreeMap::from([
                    (
                        "source".to_string(),
                        Json::Str("src/tools/coverage_frontier.rs".to_string()),
                    ),
                    (
                        "group".to_string(),
                        Json::Str("coverage_frontier_primitive".to_string()),
                    ),
                    (
                        "description".to_string(),
                        Json::Str(cap.description.to_string()),
                    ),
                    ("order".to_string(), Json::Num(cap.order as f64)),
                    ("heuristic_cost".to_string(), Json::Num(cap.cost as f64)),
                ]),
            },
        );
    }
    for (name, effort, description) in coverage_lattice::VOCABULARY.iter() {
        let aliases = vec![
            (*name).to_ascii_lowercase(),
            name.replace('-', "_"),
            name.replace('-', " "),
        ];
        push_entity(
            &mut entities,
            SearchEntity {
                kind: "capability",
                id: (*name).to_string(),
                aliases,
                text: format!("{} {}", name, description).to_ascii_lowercase(),
                details: BTreeMap::from([
                    (
                        "source".to_string(),
                        Json::Str("src/tools/coverage_lattice.rs".to_string()),
                    ),
                    (
                        "group".to_string(),
                        Json::Str("coverage_lattice_vocabulary".to_string()),
                    ),
                    (
                        "description".to_string(),
                        Json::Str((*description).to_string()),
                    ),
                    ("effort".to_string(), Json::Num(*effort as f64)),
                ]),
            },
        );
    }

    // Frontier graph metadata (prerequisites / direct blocked counts), if any.
    match load_frontier(repo) {
        Ok(frontier) => {
            sources.push(Json::Str(
                "research/axis-a/coverage-frontier.json".to_string(),
            ));
            if let Some(nodes) = frontier
                .get("capability_dependency_graph")
                .and_then(|graph| graph.get("capability_nodes"))
                .and_then(Json::as_array)
            {
                for node in nodes {
                    let Some(id) = node.get("id").and_then(Json::as_str) else {
                        continue;
                    };
                    if let Some(entity) = entities.get_mut(&("capability", id.to_string())) {
                        if let Some(prereq) = node.get("prerequisites") {
                            entity
                                .details
                                .insert("prerequisites".to_string(), prereq.clone());
                            if let Some(items) = prereq.as_array() {
                                for item in items.iter().filter_map(Json::as_str) {
                                    entity.text.push(' ');
                                    entity.text.push_str(&item.to_ascii_lowercase());
                                }
                            }
                        }
                        if let Some(count) = node.get("direct_blocked_obligations") {
                            entity
                                .details
                                .insert("direct_blocked_obligations".to_string(), count.clone());
                        }
                    }
                }
            }
        }
        Err(error) => unavailable_sources.push(Json::object([
            (
                "path",
                Json::Str("research/axis-a/coverage-frontier.json".to_string()),
            ),
            ("reason", Json::Str(error)),
        ])),
    }

    let needle = trimmed.to_ascii_lowercase();
    let needle_identity = normalize_search_identity(trimmed);
    let query_tokens = search_query_tokens(trimmed);
    let allow_token_search = !trimmed.contains('.');
    let query_token_groups: Vec<Vec<String>> = query_tokens
        .iter()
        .map(|token| search_token_synonyms(token))
        .collect();
    let kind_rank = |kind: &str| -> u8 {
        match kind {
            "task" => 0,
            "capability" => 1,
            "family" => 2,
            "domain" => 3,
            "operation" => 4,
            "architecture" => 5,
            "classification" => 6,
            _ => 7,
        }
    };
    let mut matched: Vec<(u8, &'static str, String, Json)> = Vec::new();
    let mut exact_count = 0u64;
    let mut related_count = 0u64;
    for entity in entities.values() {
        let id_lower = entity.id.to_ascii_lowercase();
        let id_identity = normalize_search_identity(&entity.id);
        let exact = id_lower == needle
            || entity
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(&needle))
            || (!needle_identity.is_empty()
                && (id_identity == needle_identity
                    || entity
                        .aliases
                        .iter()
                        .any(|alias| normalize_search_identity(alias) == needle_identity)));
        let alias_text: String = entity
            .aliases
            .iter()
            .map(|alias| alias.to_ascii_lowercase())
            .collect::<Vec<_>>()
            .join(" ");
        let haystack = format!("{} {} {}", id_lower, alias_text, entity.text);
        let token_related = allow_token_search
            && !query_token_groups.is_empty()
            && query_token_groups.iter().all(|group| {
                group
                    .iter()
                    .any(|synonym| haystack.contains(synonym.as_str()))
            });
        let related = !exact
            && (token_related
                || id_lower.contains(&needle)
                || alias_text.contains(&needle)
                || entity.text.contains(&needle));
        if !exact && !related {
            continue;
        }
        let classification = if exact { "exact" } else { "related" };
        if exact {
            exact_count += 1;
        } else {
            related_count += 1;
        }
        let mut item = BTreeMap::new();
        item.insert("kind".into(), Json::Str(entity.kind.to_string()));
        item.insert("id".into(), Json::Str(entity.id.clone()));
        item.insert(
            "classification".into(),
            Json::Str(classification.to_string()),
        );
        if !entity.aliases.is_empty() {
            item.insert(
                "aliases".into(),
                Json::Arr(entity.aliases.iter().cloned().map(Json::Str).collect()),
            );
        }
        item.insert("details".into(), Json::Obj(entity.details.clone()));
        matched.push((
            if exact { 0 } else { 1 },
            entity.kind,
            entity.id.clone(),
            Json::Obj(item),
        ));
    }
    matched.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| kind_rank(a.1).cmp(&kind_rank(b.1)))
            .then_with(|| a.2.cmp(&b.2))
    });
    let total = matched.len();
    let returned = matched.len().min(limit);
    let items: Vec<Json> = matched
        .into_iter()
        .take(limit)
        .map(|(_, _, _, item)| item)
        .collect();
    let mut counts = BTreeMap::new();
    counts.insert("total".into(), Json::Num(total as f64));
    counts.insert("exact".into(), Json::Num(exact_count as f64));
    counts.insert("related".into(), Json::Num(related_count as f64));
    counts.insert("returned".into(), Json::Num(returned as f64));
    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str(SEARCH_SCHEMA.to_string()));
    map.insert("query".into(), Json::Str(trimmed.to_string()));
    map.insert("limit".into(), Json::Num(limit as f64));
    map.insert("counts".into(), Json::Obj(counts));
    map.insert("sources".into(), Json::Arr(sources));
    map.insert("unavailable_sources".into(), Json::Arr(unavailable_sources));
    map.insert("matches".into(), Json::Arr(items));
    map.insert(
        "note".into(),
        Json::Str(
            "deterministic search over committed ledgers and vocabularies; exact means the query equals the id or a declared alias (normalized for case/punctuation); multi-token queries match all tokens with a small documented arithmetic synonym map; results are never auto-resolved to one target"
                .to_string(),
        ),
    );
    Ok(Json::Obj(map))
}

pub fn render_search_human(doc: &Json) -> String {
    let mut out = String::new();
    let counts = doc.get("counts");
    let number = |key: &str| -> String {
        counts
            .and_then(|c| c.get(key))
            .map(coverage::json_display)
            .unwrap_or_else(|| "0".to_string())
    };
    out.push_str(&format!(
        "search {:?}: total={} exact={} related={} returned={} limit={}\n",
        doc.get("query").and_then(Json::as_str).unwrap_or(""),
        number("total"),
        number("exact"),
        number("related"),
        number("returned"),
        doc.get("limit")
            .map(coverage::json_display)
            .unwrap_or_else(|| "?".to_string())
    ));
    if let Some(Json::Arr(items)) = doc.get("matches") {
        for item in items {
            out.push_str(&format!(
                "  [{}] {} {}",
                item.get("classification")
                    .and_then(Json::as_str)
                    .unwrap_or("?"),
                item.get("kind").and_then(Json::as_str).unwrap_or("?"),
                item.get("id").and_then(Json::as_str).unwrap_or("?")
            ));
            if let Some(details) = item.get("details") {
                let encoded = json::encode(details);
                let trimmed: String = encoded.chars().take(160).collect();
                out.push_str(&format!(" — {trimmed}"));
            }
            out.push('\n');
        }
    }
    if let Some(Json::Arr(unavailable)) = doc.get("unavailable_sources") {
        for item in unavailable {
            out.push_str(&format!(
                "  unavailable source {}: {}\n",
                item.get("path").and_then(Json::as_str).unwrap_or("?"),
                item.get("reason").and_then(Json::as_str).unwrap_or("?")
            ));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Status summary
// ---------------------------------------------------------------------------

pub fn status_json(repo_root: &Path, state_dir: &Path) -> Json {
    let doctor = doctor::doctor_json(repo_root, state_dir);
    let doctor_exit = doctor::doctor_exit_code(&doctor);
    let checks_brief: Vec<Json> = doctor
        .get("checks")
        .and_then(Json::as_array)
        .map(|checks| {
            checks
                .iter()
                .map(|check| {
                    Json::object([
                        (
                            "name",
                            check
                                .get("name")
                                .cloned()
                                .unwrap_or_else(|| Json::Str("".to_string())),
                        ),
                        (
                            "status",
                            check
                                .get("status")
                                .cloned()
                                .unwrap_or_else(|| Json::Str("".to_string())),
                        ),
                        (
                            "detail",
                            check
                                .get("detail")
                                .cloned()
                                .unwrap_or_else(|| Json::Str("".to_string())),
                        ),
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    let find_check_data = |name: &str| -> Json {
        doctor
            .get("checks")
            .and_then(Json::as_array)
            .and_then(|checks| {
                checks
                    .iter()
                    .find(|check| check.get("name").and_then(Json::as_str) == Some(name))
                    .and_then(|check| check.get("data"))
                    .cloned()
            })
            .unwrap_or(Json::Null)
    };
    let environment = Json::object([
        ("os", Json::Str(std::env::consts::OS.to_string())),
        ("arch", Json::Str(std::env::consts::ARCH.to_string())),
        ("python_invoked", Json::Bool(false)),
        ("network", Json::Bool(false)),
        (
            "doctor",
            Json::object([
                (
                    "schema",
                    doctor
                        .get("schema")
                        .cloned()
                        .unwrap_or_else(|| Json::Str("tekmerion.doctor/1".to_string())),
                ),
                (
                    "summary",
                    doctor.get("summary").cloned().unwrap_or_else(|| Json::Null),
                ),
                ("exit_code", Json::Num(doctor_exit as f64)),
                ("checks", Json::Arr(checks_brief)),
                ("runtime", find_check_data("runtime")),
                ("memory", find_check_data("memory")),
            ]),
        ),
    ]);

    let store = RunStore::new(state_dir);
    let mut by_status: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_verdict: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_target_kind: BTreeMap<String, u64> = BTreeMap::new();
    let mut latest: Option<(u64, String, Json)> = None;
    let state = match store.list_runs() {
        Ok(runs) => {
            for (meta, paths) in &runs {
                *by_status.entry(meta.status.clone()).or_insert(0) += 1;
                *by_target_kind.entry(meta.target_kind.clone()).or_insert(0) += 1;
                if let Some(verdict) = &meta.verdict {
                    *by_verdict.entry(verdict.clone()).or_insert(0) += 1;
                }
                let candidate = Json::object([
                    ("run_id", Json::Str(meta.run_id.clone())),
                    ("status", Json::Str(meta.status.clone())),
                    (
                        "verdict",
                        meta.verdict.clone().map(Json::Str).unwrap_or(Json::Null),
                    ),
                    (
                        "exit_code",
                        meta.exit_code
                            .map(|code| Json::Num(code as f64))
                            .unwrap_or(Json::Null),
                    ),
                    ("target", Json::Str(meta.target.clone())),
                    ("target_kind", Json::Str(meta.target_kind.clone())),
                    ("started_unix_ms", Json::Num(meta.started_unix_ms as f64)),
                    (
                        "has_result",
                        Json::Bool(store.read_result(paths).ok().flatten().is_some()),
                    ),
                ]);
                let replace = match &latest {
                    Some((started, run_id, _)) => {
                        meta.started_unix_ms > *started
                            || (meta.started_unix_ms == *started && meta.run_id > *run_id)
                    }
                    None => true,
                };
                if replace {
                    latest = Some((meta.started_unix_ms, meta.run_id.clone(), candidate));
                }
            }
            Json::object([
                ("available", Json::Bool(true)),
                ("readable", Json::Bool(true)),
                (
                    "state_dir",
                    Json::Str(state_dir.to_string_lossy().into_owned()),
                ),
                ("runs_total", Json::Num(runs.len() as f64)),
                ("by_status", string_to_count_map(&by_status)),
                ("by_verdict", string_to_count_map(&by_verdict)),
                ("by_target_kind", string_to_count_map(&by_target_kind)),
                (
                    "latest_run",
                    latest.map(|(_, _, value)| value).unwrap_or(Json::Null),
                ),
                ("error", Json::Null),
            ])
        }
        Err(error) => Json::object([
            ("available", Json::Bool(false)),
            ("readable", Json::Bool(false)),
            (
                "state_dir",
                Json::Str(state_dir.to_string_lossy().into_owned()),
            ),
            ("runs_total", Json::Null),
            ("by_status", Json::Null),
            ("by_verdict", Json::Null),
            ("by_target_kind", Json::Null),
            ("latest_run", Json::Null),
            ("error", Json::Str(error)),
        ]),
    };
    let verdict_count = |name: &str| -> Json {
        match state.get("by_verdict").and_then(|value| value.get(name)) {
            Some(Json::Num(n)) => Json::Num(*n),
            _ => {
                if state.get("available").and_then(Json::as_bool) == Some(true) {
                    Json::Num(0.0)
                } else {
                    Json::Null
                }
            }
        }
    };
    let verification = Json::object([
        (
            "source",
            Json::Str("local run journal metadata under the state directory".to_string()),
        ),
        (
            "available",
            state.get("available").cloned().unwrap_or(Json::Bool(false)),
        ),
        (
            "runs_total",
            state.get("runs_total").cloned().unwrap_or(Json::Null),
        ),
        (
            "by_verdict",
            state.get("by_verdict").cloned().unwrap_or(Json::Null),
        ),
        ("verified", verdict_count("verified")),
        ("disproved", verdict_count("disproved")),
        ("unsupported", verdict_count("unsupported")),
        ("inconclusive", verdict_count("inconclusive")),
        ("interrupted", verdict_count("interrupted")),
        ("resource_exhausted", verdict_count("resource-exhausted")),
        ("internal_error", verdict_count("internal-error")),
        (
            "latest_run",
            state.get("latest_run").cloned().unwrap_or(Json::Null),
        ),
        (
            "note",
            Json::Str(
                "historical run metadata only; status does not re-execute verification".to_string(),
            ),
        ),
    ]);

    let coverage_status = match coverage::build_dashboard(
        repo_root,
        &coverage::CoverageFilters::default(),
        false,
        false,
        None,
    ) {
        Ok(dashboard) => {
            let progress = dashboard.get("progress");
            let get_progress = |key: &str| -> Json {
                progress
                    .and_then(|p| p.get(key))
                    .cloned()
                    .unwrap_or(Json::Null)
            };
            let facets: Vec<Json> = dashboard
                .get("facets_unavailable")
                .and_then(Json::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.get("facet").and_then(Json::as_str))
                        .map(|name| Json::Str(name.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            Json::object([
                ("available", Json::Bool(true)),
                (
                    "source",
                    Json::Str(
                        "research/axis-a/coverage.csv + research/axis-a/coverage-summary.json"
                            .to_string(),
                    ),
                ),
                ("total", get_progress("total")),
                ("official_accepted", get_progress("accepted")),
                ("unsupported", get_progress("unsupported")),
                ("fraction_accepted", get_progress("fraction_accepted")),
                (
                    "baseline_matches_current",
                    get_progress("baseline_matches_current"),
                ),
                (
                    "by_status",
                    dashboard.get("by_status").cloned().unwrap_or(Json::Null),
                ),
                ("facets_unavailable", Json::Arr(facets)),
                ("error", Json::Null),
            ])
        }
        Err(error) => Json::object([
            ("available", Json::Bool(false)),
            ("total", Json::Null),
            ("official_accepted", Json::Null),
            ("unsupported", Json::Null),
            ("fraction_accepted", Json::Null),
            ("baseline_matches_current", Json::Null),
            ("by_status", Json::Null),
            ("facets_unavailable", Json::Null),
            ("error", Json::Str(error)),
        ]),
    };

    Json::object([
        ("schema", Json::Str(STATUS_SCHEMA.to_string())),
        ("tool", Json::Str("tekmerion".to_string())),
        ("tool_version", Json::Str(TOOL_VERSION.to_string())),
        ("generated_unix_ms", Json::Num(proc::now_unix_ms() as f64)),
        (
            "repo_root",
            Json::Str(repo_root.to_string_lossy().into_owned()),
        ),
        (
            "state_dir",
            Json::Str(state_dir.to_string_lossy().into_owned()),
        ),
        ("environment", environment),
        ("state", state),
        ("verification", verification),
        ("coverage", coverage_status),
    ])
}

pub fn render_status_human(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "tekmerion status ({}) — {} {}\n",
        doc.get("tool_version")
            .and_then(Json::as_str)
            .unwrap_or("?"),
        doc.get("environment")
            .and_then(|e| e.get("os"))
            .and_then(Json::as_str)
            .unwrap_or("?"),
        doc.get("environment")
            .and_then(|e| e.get("arch"))
            .and_then(Json::as_str)
            .unwrap_or("?")
    ));
    if let Some(summary) = doc
        .get("environment")
        .and_then(|e| e.get("doctor"))
        .and_then(|d| d.get("summary"))
    {
        out.push_str(&format!(
            "doctor: ok={} warn={} fail={} exit_code={}\n",
            summary
                .get("ok")
                .map(coverage::json_display)
                .unwrap_or_default(),
            summary
                .get("warn")
                .map(coverage::json_display)
                .unwrap_or_default(),
            summary
                .get("fail")
                .map(coverage::json_display)
                .unwrap_or_default(),
            summary
                .get("exit_code")
                .map(coverage::json_display)
                .unwrap_or_default()
        ));
    }
    if let Some(state) = doc.get("state") {
        out.push_str(&format!(
            "state: {} runs={} available={}\n",
            state.get("state_dir").and_then(Json::as_str).unwrap_or("?"),
            state
                .get("runs_total")
                .map(coverage::json_display)
                .unwrap_or_else(|| "unavailable".to_string()),
            state
                .get("available")
                .and_then(Json::as_bool)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "false".to_string())
        ));
        if let Some(error) = state.get("error").and_then(Json::as_str) {
            out.push_str(&format!("  error: {error}\n"));
        }
    }
    if let Some(verification) = doc.get("verification") {
        out.push_str(&format!(
            "verification: verified={} inconclusive={} unsupported={} disproved={}\n",
            verification
                .get("verified")
                .map(coverage::json_display)
                .unwrap_or_else(|| "unavailable".to_string()),
            verification
                .get("inconclusive")
                .map(coverage::json_display)
                .unwrap_or_else(|| "unavailable".to_string()),
            verification
                .get("unsupported")
                .map(coverage::json_display)
                .unwrap_or_else(|| "unavailable".to_string()),
            verification
                .get("disproved")
                .map(coverage::json_display)
                .unwrap_or_else(|| "unavailable".to_string())
        ));
    }
    if let Some(coverage) = doc.get("coverage") {
        if coverage.get("available").and_then(Json::as_bool) == Some(true) {
            out.push_str(&format!(
                "coverage: {}/{} official_accepted ({} unsupported) baseline_matches_current={}\n",
                coverage
                    .get("official_accepted")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string()),
                coverage
                    .get("total")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string()),
                coverage
                    .get("unsupported")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string()),
                coverage
                    .get("baseline_matches_current")
                    .and_then(Json::as_bool)
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".to_string())
            ));
        } else {
            out.push_str(&format!(
                "coverage: unavailable ({})\n",
                coverage
                    .get("error")
                    .and_then(Json::as_str)
                    .unwrap_or("no reason recorded")
            ));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Read-only inspection
// ---------------------------------------------------------------------------

fn display_path(repo_root: &Path, path: &Path) -> String {
    path.strip_prefix(repo_root)
        .map(|relative| relative.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string_lossy().into_owned())
}

fn inspect_error_not_found(message: impl Into<String>) -> StructuredError {
    StructuredError::new(ErrorClass::NotFound, message)
        .with_recovery("list runs with `tekmerion runs list`, search tasks with `tekmerion search <query>`, or pass a supported artifact path")
}

fn inspect_error_unsupported(message: impl Into<String>) -> StructuredError {
    StructuredError::new(ErrorClass::Unsupported, message).with_recovery(
        "inspect supports run ids, native certificates, tekmerion.claim/1 documents, tekmerion.evidence-bundle/1 manifests and task ids",
    )
}

pub fn inspect_target(
    repo_root: &Path,
    state_dir: &Path,
    target: &str,
    kind_override: Option<&str>,
    include_events: bool,
    replay: bool,
) -> Result<Json, StructuredError> {
    let kind = kind_override.unwrap_or("auto").trim().to_ascii_lowercase();
    if !matches!(
        kind.as_str(),
        "auto" | "run" | "certificate" | "claim" | "evidence-bundle" | "task"
    ) {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            format!(
                "unknown --kind {kind_override:?}; expected auto|run|certificate|claim|evidence-bundle|task"
            ),
        )
        .with_recovery("pass --kind auto|run|certificate|claim|evidence-bundle|task"));
    }
    let store = RunStore::new(state_dir);
    let path = {
        let candidate = Path::new(target.trim());
        if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            repo_root.join(candidate)
        }
    };
    match kind.as_str() {
        "run" => {
            let doc = verify::inspect_run_json(
                &store,
                target.trim(),
                include_events,
                replay,
                repo_root,
                false,
            )?;
            Ok(doc)
        }
        "task" => inspect_task(repo_root, target.trim()),
        "certificate" | "claim" | "evidence-bundle" => {
            inspect_file(repo_root, &path, target.trim(), Some(kind.as_str()))
        }
        "auto" => {
            if path.is_file() {
                inspect_file(repo_root, &path, target.trim(), None)
            } else if path.is_dir() {
                Err(inspect_error_unsupported(format!(
                    "target {target:?} is a directory; inspect does not scan directories"
                )))
            } else {
                let selector = target.trim();
                let run_like = matches!(selector, "latest" | "previous")
                    || store
                        .list_runs()
                        .map(|runs| {
                            runs.iter()
                                .any(|(meta, _)| meta.run_id.starts_with(selector))
                        })
                        .unwrap_or(false);
                if run_like {
                    match verify::inspect_run_json(
                        &store,
                        selector,
                        include_events,
                        replay,
                        repo_root,
                        false,
                    ) {
                        Ok(doc) => Ok(doc),
                        Err(error) if error.class == ErrorClass::InvalidInput => Err(error),
                        Err(_) if selector.contains('.') && !selector.contains('/') => {
                            inspect_task(repo_root, selector)
                        }
                        Err(_) => Err(inspect_error_not_found(format!(
                            "inspect target {target:?} not found as a run id, file, or task id"
                        ))),
                    }
                } else if selector.contains('.') && !selector.contains('/') {
                    inspect_task(repo_root, selector)
                } else {
                    Err(inspect_error_not_found(format!(
                        "inspect target {target:?} not found as a run id, file, or task id"
                    )))
                }
            }
        }
        _ => unreachable!("validated above"),
    }
}

fn inspect_task(repo_root: &Path, task: &str) -> Result<Json, StructuredError> {
    match verify::task_summary_json(repo_root, task) {
        Ok(summary) => Ok(Json::object([
            ("schema", Json::Str(INSPECT_SCHEMA.to_string())),
            ("kind", Json::Str("task".to_string())),
            ("target", Json::Str(task.to_string())),
            ("task_summary", summary),
            (
                "scope",
                Json::Str(
                    "read-only committed-ledger task summary (verify::task_summary_json); the checker is not re-executed"
                        .to_string(),
                ),
            ),
            (
                "authority",
                Json::object([
                    ("python_invoked", Json::Bool(false)),
                    ("verdict_issued", Json::Bool(false)),
                ]),
            ),
        ])),
        Err(error) => {
            if let Some(rest) = error.strip_prefix("task-not-found:") {
                Err(inspect_error_not_found(format!(
                    "task id {rest:?} not found in research/axis-a/coverage.csv"
                )))
            } else {
                Err(StructuredError::new(ErrorClass::Internal, error))
            }
        }
    }
}

fn infer_inspect_kind(path: &Path, bytes: &[u8]) -> Option<TargetKind> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]);
    if head.starts_with("tekmerion-native-cert v1")
        || head.trim_start().starts_with("tekmerion-native-cert v1")
        || path.extension().and_then(|ext| ext.to_str()) == Some("cert")
    {
        return Some(TargetKind::Certificate);
    }
    if let Ok(value) = json::parse(bytes) {
        let schema = value.get("schema").and_then(Json::as_str).unwrap_or("");
        if schema == claim_mod::CLAIM_SCHEMA {
            return Some(TargetKind::Claim);
        }
        if schema == evidence_bundle::EVIDENCE_BUNDLE_SCHEMA {
            return Some(TargetKind::EvidenceBundle);
        }
    }
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".claim.json"))
    {
        return Some(TargetKind::Claim);
    }
    None
}

fn inspect_file(
    repo_root: &Path,
    path: &Path,
    target: &str,
    forced_kind: Option<&str>,
) -> Result<Json, StructuredError> {
    if !path.is_file() {
        return Err(inspect_error_not_found(format!(
            "target file not found: {}",
            path.display()
        )));
    }
    let bytes = fs::read(path).map_err(|error| {
        StructuredError::new(
            ErrorClass::Refused,
            format!("cannot read target {}: {error}", path.display()),
        )
        .with_recovery("check file permissions and the repository root (--repo)")
    })?;
    let digest = sha256::hex(&bytes);
    let inferred = infer_inspect_kind(path, &bytes);
    let kind = match (forced_kind, inferred) {
        (Some("certificate"), _) => TargetKind::Certificate,
        (Some("claim"), _) => TargetKind::Claim,
        (Some("evidence-bundle"), _) => TargetKind::EvidenceBundle,
        (Some(other), _) => {
            return Err(StructuredError::new(
                ErrorClass::InvalidInput,
                format!("unknown --kind {other:?} for file inspection"),
            ))
        }
        (None, Some(kind)) => kind,
        (None, None) => {
            return Err(inspect_error_unsupported(format!(
                "unrecognized file kind for {} (expected native certificate, tekmerion.claim/1 JSON, or tekmerion.evidence-bundle/1 manifest)",
                path.display()
            )))
        }
    };
    let relative = display_path(repo_root, path);
    match kind {
        TargetKind::Certificate => {
            let report = refcheck::diagnose(path);
            let stages: Vec<Json> = report
                .stages
                .iter()
                .map(|stage| {
                    Json::object([
                        ("stage", Json::Str(stage.stage.name().to_string())),
                        (
                            "step_id",
                            stage
                                .step_id
                                .map(|id| Json::Num(id as f64))
                                .unwrap_or(Json::Null),
                        ),
                        ("outcome", Json::Str(stage.outcome.label().to_string())),
                        (
                            "reason",
                            stage
                                .outcome
                                .reason()
                                .map(|reason| Json::Str(reason.to_string()))
                                .unwrap_or(Json::Null),
                        ),
                        ("detail", Json::Str(stage.detail.clone())),
                        (
                            "elapsed_ms",
                            Json::Num((stage.millis() * 1000.0).round() / 1000.0),
                        ),
                    ])
                })
                .collect();
            let blobs: Vec<Json> = report
                .blobs
                .iter()
                .map(|blob| {
                    Json::object([
                        ("kind", Json::Str(blob.kind.clone())),
                        ("declared_digest", Json::Str(blob.declared_digest.clone())),
                        ("computed_digest", Json::Str(blob.computed_digest.clone())),
                        ("declared_len", Json::Num(blob.declared_len as f64)),
                        ("actual_len", Json::Num(blob.actual_len as f64)),
                        ("digest_ok", Json::Bool(blob.digest_ok)),
                        ("length_ok", Json::Bool(blob.length_ok)),
                        ("ok", Json::Bool(blob.ok())),
                        (
                            "decode_error",
                            blob.decode_error
                                .clone()
                                .map(Json::Str)
                                .unwrap_or(Json::Null),
                        ),
                    ])
                })
                .collect();
            let accepted_stages = report
                .stages
                .iter()
                .filter(|stage| stage.outcome.is_ok())
                .count();
            let refused_stages = report
                .stages
                .iter()
                .filter(|stage| matches!(stage.outcome, refcheck::Outcome::Refused(_)))
                .count();
            Ok(Json::object([
                ("schema", Json::Str(INSPECT_SCHEMA.to_string())),
                ("kind", Json::Str("certificate".to_string())),
                ("target", Json::Str(target.to_string())),
                ("path", Json::Str(relative)),
                ("bytes", Json::Num(bytes.len() as f64)),
                ("sha256", Json::Str(digest)),
                (
                    "certificate",
                    Json::object([
                        ("verdict", Json::Str(report.verdict())),
                        ("accepted", Json::Bool(report.accepted())),
                        ("file_len", Json::Num(report.file_len as f64)),
                        (
                            "file_digest",
                            report
                                .file_digest
                                .clone()
                                .map(Json::Str)
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "proposition",
                            report
                                .proposition
                                .clone()
                                .map(Json::Str)
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "proposition_digest",
                            report
                                .proposition_digest
                                .clone()
                                .map(Json::Str)
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "annotated_deletions",
                            report
                                .annotated_deletions
                                .map(|n| Json::Num(n as f64))
                                .unwrap_or(Json::Null),
                        ),
                        ("blobs", Json::Arr(blobs)),
                        ("stages", Json::Arr(stages)),
                        (
                            "counts",
                            Json::object([
                                ("stages", Json::Num(report.stages.len() as f64)),
                                ("accepted", Json::Num(accepted_stages as f64)),
                                ("refused", Json::Num(refused_stages as f64)),
                            ]),
                        ),
                    ]),
                ),
                (
                    "scope",
                    Json::Str(
                        "read-only native certificate inspection via refcheck::diagnose; no run journal is written"
                            .to_string(),
                    ),
                ),
                (
                    "authority",
                    Json::object([
                        ("python_invoked", Json::Bool(false)),
                        (
                            "verdict_path",
                            Json::Str("crate::native::check / crate::native::lrat::check via refcheck::diagnose".to_string()),
                        ),
                    ]),
                ),
            ]))
        }
        TargetKind::Claim => {
            let claim = claim_mod::load_claim(path).map_err(
                |claim_mod::ClaimValidationError(message)| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("invalid claim: {message}"),
                    )
                },
            )?;
            let required: Vec<Json> = claim
                .required
                .iter()
                .map(|role| {
                    Json::object([
                        ("role", Json::Str(role.role.clone())),
                        ("kind", Json::Str(role.kind.clone())),
                        ("path", Json::Str(role.path.clone())),
                        ("sha256", Json::Str(role.sha256.clone())),
                        ("target", Json::Str(role.target.clone())),
                        ("transition", Json::Str(role.transition.clone())),
                        ("capability", Json::Str(role.capability.clone())),
                    ])
                })
                .collect();
            Ok(Json::object([
                ("schema", Json::Str(INSPECT_SCHEMA.to_string())),
                ("kind", Json::Str("claim".to_string())),
                ("target", Json::Str(target.to_string())),
                ("path", Json::Str(relative)),
                ("bytes", Json::Num(bytes.len() as f64)),
                ("sha256", Json::Str(digest)),
                (
                    "claim",
                    Json::object([
                        ("schema", Json::Str(claim.schema.clone())),
                        ("id", Json::Str(claim.id.clone())),
                        ("statement", Json::Str(claim.statement.clone())),
                        (
                            "target",
                            Json::object([
                                ("kind", Json::Str(claim.target.kind.clone())),
                                ("name", Json::Str(claim.target.name.clone())),
                                ("task", Json::Str(claim.target.task.clone())),
                            ]),
                        ),
                        ("transition", Json::Str(claim.transition.clone())),
                        ("required", Json::Arr(required)),
                        (
                            "chain",
                            Json::Arr(claim.chain.iter().cloned().map(Json::Str).collect()),
                        ),
                    ]),
                ),
                (
                    "scope",
                    Json::Str(
                        "read-only claim metadata parsed by claim::load_claim; role validation/assessment is performed by `verify`/`check`, not by `inspect`"
                            .to_string(),
                    ),
                ),
                (
                    "authority",
                    Json::object([
                        ("python_invoked", Json::Bool(false)),
                        ("verdict_issued", Json::Bool(false)),
                    ]),
                ),
            ]))
        }
        TargetKind::EvidenceBundle => {
            let (_raw, manifest_digest, manifest) = evidence_bundle::read_evidence_manifest(path)
                .map_err(|error| {
                StructuredError::new(
                    ErrorClass::InvalidInput,
                    format!("invalid evidence-bundle manifest: {error}"),
                )
            })?;
            let bundle_root = path.parent().unwrap_or_else(|| Path::new("."));
            let mut files_json = Vec::new();
            if let Some(Json::Arr(files)) = manifest.get("files") {
                for item in files {
                    let name = item.get("name").and_then(Json::as_str).unwrap_or("");
                    let expected_sha = item.get("sha256").and_then(Json::as_str).unwrap_or("");
                    let expected_bytes = item.get("bytes").and_then(Json::as_u64);
                    let path_problem = evidence_bundle::bundle_path_problem(name);
                    let candidate = bundle_root.join(name);
                    let (exists, actual_sha, actual_bytes) =
                        if path_problem.is_none() && candidate.is_file() {
                            match fs::read(&candidate) {
                                Ok(payload) => (
                                    true,
                                    Some(sha256::hex(&payload)),
                                    Some(payload.len() as u64),
                                ),
                                Err(_) => (false, None, None),
                            }
                        } else {
                            (false, None, None)
                        };
                    let digest_ok = actual_sha
                        .as_deref()
                        .is_some_and(|sha| sha.eq_ignore_ascii_case(expected_sha));
                    let bytes_ok = match (actual_bytes, expected_bytes) {
                        (Some(actual), Some(expected)) => actual == expected,
                        _ => false,
                    };
                    files_json.push(Json::object([
                        ("name", Json::Str(name.to_string())),
                        ("expected_sha256", Json::Str(expected_sha.to_string())),
                        (
                            "actual_sha256",
                            actual_sha.clone().map(Json::Str).unwrap_or(Json::Null),
                        ),
                        (
                            "expected_bytes",
                            expected_bytes
                                .map(|n| Json::Num(n as f64))
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "actual_bytes",
                            actual_bytes
                                .map(|n| Json::Num(n as f64))
                                .unwrap_or(Json::Null),
                        ),
                        ("exists", Json::Bool(exists)),
                        ("digest_ok", Json::Bool(digest_ok)),
                        ("bytes_ok", Json::Bool(bytes_ok)),
                        (
                            "path_problem",
                            path_problem.clone().map(Json::Str).unwrap_or(Json::Null),
                        ),
                    ]));
                }
            }
            let verdict = manifest.get("verdict").cloned().unwrap_or(Json::Null);
            let mut manifest_summary = BTreeMap::new();
            for key in ["schema", "task", "created_utc", "format_version"] {
                if let Some(value) = manifest.get(key) {
                    manifest_summary.insert(key.to_string(), value.clone());
                }
            }
            manifest_summary.insert("verdict".into(), verdict);
            manifest_summary.insert("manifest_sha256".into(), Json::Str(manifest_digest.clone()));
            manifest_summary.insert("files".into(), Json::Arr(files_json));
            Ok(Json::object([
                ("schema", Json::Str(INSPECT_SCHEMA.to_string())),
                ("kind", Json::Str("evidence-bundle".to_string())),
                ("target", Json::Str(target.to_string())),
                ("path", Json::Str(relative)),
                ("bytes", Json::Num(bytes.len() as f64)),
                ("sha256", Json::Str(digest)),
                ("evidence_bundle", Json::Obj(manifest_summary)),
                (
                    "scope",
                    Json::Str(
                        "read-only evidence-bundle manifest inspection via evidence_bundle::read_evidence_manifest; member file presence/digests are reported but full bundle validation is performed by `verify`/`check`"
                            .to_string(),
                    ),
                ),
                (
                    "authority",
                    Json::object([
                        ("python_invoked", Json::Bool(false)),
                        ("verdict_issued", Json::Bool(false)),
                    ]),
                ),
            ]))
        }
        TargetKind::Task => Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "a task target is an id, not a file path",
        )),
    }
}

pub fn render_inspect_human(doc: &Json) -> String {
    let schema = doc.get("schema").and_then(Json::as_str).unwrap_or("");
    if schema == "tekmerion.run-inspect/1" {
        return verify::render_inspect_human(doc, true);
    }
    let mut out = String::new();
    out.push_str(&format!(
        "inspect {}: {} {}\n",
        doc.get("kind").and_then(Json::as_str).unwrap_or("?"),
        doc.get("target").and_then(Json::as_str).unwrap_or("?"),
        doc.get("path")
            .and_then(Json::as_str)
            .map(|path| format!("({path})"))
            .unwrap_or_default()
    ));
    if let Some(certificate) = doc.get("certificate") {
        out.push_str(&format!(
            "  certificate verdict={} accepted={} stages={} accepted_stages={} refused_stages={}\n",
            certificate
                .get("verdict")
                .and_then(Json::as_str)
                .unwrap_or("?"),
            certificate
                .get("accepted")
                .and_then(Json::as_bool)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".to_string()),
            certificate
                .get("counts")
                .and_then(|c| c.get("stages"))
                .map(coverage::json_display)
                .unwrap_or_default(),
            certificate
                .get("counts")
                .and_then(|c| c.get("accepted"))
                .map(coverage::json_display)
                .unwrap_or_default(),
            certificate
                .get("counts")
                .and_then(|c| c.get("refused"))
                .map(coverage::json_display)
                .unwrap_or_default()
        ));
        if let Some(proposition) = certificate.get("proposition").and_then(Json::as_str) {
            out.push_str(&format!("  proposition: {proposition}\n"));
        }
    }
    if let Some(claim) = doc.get("claim") {
        out.push_str(&format!(
            "  claim id={} transition={} required_roles={}\n",
            claim.get("id").and_then(Json::as_str).unwrap_or("?"),
            claim
                .get("transition")
                .and_then(Json::as_str)
                .unwrap_or("?"),
            claim
                .get("required")
                .and_then(Json::as_array)
                .map(|items| items.len())
                .unwrap_or(0)
        ));
    }
    if let Some(bundle) = doc.get("evidence_bundle") {
        let files = bundle.get("files").and_then(Json::as_array);
        if let Some(files) = files {
            let ok = files
                .iter()
                .filter(|file| {
                    file.get("exists").and_then(Json::as_bool) == Some(true)
                        && file.get("digest_ok").and_then(Json::as_bool) == Some(true)
                        && file.get("bytes_ok").and_then(Json::as_bool) == Some(true)
                })
                .count();
            out.push_str(&format!(
                "  evidence_bundle task={} files={}/{} member-digests-ok\n",
                bundle.get("task").and_then(Json::as_str).unwrap_or("?"),
                ok,
                files.len()
            ));
        }
    }
    if let Some(task) = doc.get("task_summary") {
        out.push_str(&format!(
            "  task: {}\n",
            json::encode(task).chars().take(240).collect::<String>()
        ));
    }
    if let Some(scope) = doc.get("scope").and_then(Json::as_str) {
        out.push_str(&format!("  scope: {scope}\n"));
    }
    out
}

// ---------------------------------------------------------------------------
// Completion candidates (hidden `__complete` helper)
// ---------------------------------------------------------------------------

pub const COMPLETION_CAP: usize = 200;

pub fn completion_candidates(
    repo_root: &Path,
    state_dir: &Path,
    kind: &str,
    prefix: &str,
) -> Result<Vec<String>, String> {
    let needle = prefix.trim().to_ascii_lowercase();
    let mut values: Vec<String> = Vec::new();
    match kind.trim().to_ascii_lowercase().as_str() {
        "target" => {
            values.extend(task_candidates(repo_root));
            values.extend(certificate_candidates(repo_root));
            values.extend(claim_candidates(repo_root));
        }
        "task" => values.extend(task_candidates(repo_root)),
        "certificate" | "cert" => values.extend(certificate_candidates(repo_root)),
        "claim" | "claims" => values.extend(claim_candidates(repo_root)),
        "arch" | "architecture" | "architectures" => {
            if let Ok(rows) = coverage::load_rows(repo_root) {
                let mut set = BTreeSet::new();
                for row in rows {
                    if !row.arch.trim().is_empty() {
                        set.insert(row.arch.trim().to_string());
                    }
                }
                values.extend(set);
            }
        }
        "family" | "families" => {
            let mut set = BTreeSet::new();
            if let Ok(rows) = coverage::load_rows(repo_root) {
                for row in rows {
                    if !row.family.trim().is_empty() {
                        set.insert(row.family.trim().to_string());
                    }
                }
            }
            if let Ok(families) = load_families(repo_root) {
                for family in families {
                    if let Some(name) = family.get("family") {
                        if !name.trim().is_empty() {
                            set.insert(name.trim().to_string());
                        }
                    }
                }
            }
            values.extend(set);
        }
        "op" | "operation" | "operations" => {
            if let Ok(rows) = coverage::load_rows(repo_root) {
                let mut set = BTreeSet::new();
                for row in rows {
                    if !row.op.trim().is_empty() {
                        set.insert(row.op.trim().to_string());
                    }
                }
                values.extend(set);
            }
        }
        "run" | "runs" | "run-id" => {
            let store = RunStore::new(state_dir);
            if let Ok(runs) = store.list_runs() {
                let mut set = BTreeSet::new();
                for (meta, _) in runs {
                    set.insert(meta.run_id);
                }
                values.extend(set);
            }
        }
        "schema" | "schemas" => {
            let dir = repo_root.join(SCHEMAS_DIR);
            if let Ok(entries) = fs::read_dir(&dir) {
                let mut names: Vec<PathBuf> = entries
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| {
                        path.is_file()
                            && path
                                .extension()
                                .and_then(|ext| ext.to_str())
                                .is_some_and(|ext| ext == "json")
                    })
                    .collect();
                names.sort();
                for path in names {
                    if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                        values.push(name.to_string());
                    }
                    if let Ok(bytes) = fs::read(&path) {
                        if let Ok(parsed) = json::parse(&bytes) {
                            if let Some(id) = parsed.get("$id").and_then(Json::as_str) {
                                values.push(id.to_string());
                            }
                        }
                    }
                }
            }
        }
        other => {
            return Err(format!(
                "unknown completion kind {other:?}; expected target|task|certificate|claim|arch|family|op|run|schema"
            ))
        }
    }
    let mut filtered: Vec<String> = values
        .into_iter()
        .filter(|value| needle.is_empty() || value.to_ascii_lowercase().starts_with(&needle))
        .collect();
    filtered.sort();
    filtered.dedup();
    filtered.truncate(COMPLETION_CAP);
    Ok(filtered)
}

fn task_candidates(repo_root: &Path) -> Vec<String> {
    coverage::load_rows(repo_root)
        .map(|rows| rows.into_iter().map(|row| row.task).collect())
        .unwrap_or_default()
}

fn certificate_candidates(repo_root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let dir = repo_root.join("tests/fixtures/native");
    if let Ok(entries) = fs::read_dir(&dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext == "cert")
            })
            .collect();
        files.sort();
        for path in files {
            out.push(display_path(repo_root, &path));
        }
    }
    out
}

fn claim_candidates(repo_root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let dir = repo_root.join("research/assessments/claims");
    if let Ok(entries) = fs::read_dir(&dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.is_file()
                    && path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.ends_with(".claim.json"))
            })
            .collect();
        files.sort();
        for path in files {
            out.push(display_path(repo_root, &path));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Shell completion script generation
// ---------------------------------------------------------------------------

pub fn generate_completion_script(shell: &str, commands: &[&str]) -> Result<String, String> {
    let command_list = commands.join(" ");
    match shell.trim().to_ascii_lowercase().as_str() {
        "bash" => Ok(format!(
            "# tekmerion bash completion (generated by `tekmerion completion bash`)\n\
# Contextual candidates come from the internal helper `tekmerion __complete`.\n\
_tekmerion_complete() {{\n\
  local cur prev cmd\n\
  COMPREPLY=()\n\
  cur=\"${{COMP_WORDS[COMP_CWORD]}}\"\n\
  prev=\"${{COMP_WORDS[COMP_CWORD-1]}}\"\n\
  cmd=\"${{COMP_WORDS[1]}}\"\n\
  local commands=\"{commands}\"\n\
  local -a cands\n\
  case \"$prev\" in\n\
    --format) COMPREPLY=( $(compgen -W \"human json ndjson\" -- \"$cur\") ); return 0 ;;\n\
    --kind) COMPREPLY=( $(compgen -W \"auto certificate claim task evidence-bundle run\" -- \"$cur\") ); return 0 ;;\n\
    --color) COMPREPLY=( $(compgen -W \"auto always never\" -- \"$cur\") ); return 0 ;;\n\
    --theme) COMPREPLY=( $(compgen -W \"default monochrome high-contrast\" -- \"$cur\") ); return 0 ;;\n\
    --tree) COMPREPLY=( $(compgen -W \"expanded compact collapsed\" -- \"$cur\") ); return 0 ;;\n\
    --presentation) COMPREPLY=( $(compgen -W \"compact detailed interactive\" -- \"$cur\") ); return 0 ;;\n\
    --arch) cands=( $( tekmerion __complete arch \"$cur\" 2>/dev/null ) ); COMPREPLY=( $(compgen -W \"${{cands[*]}}\" -- \"$cur\") ); return 0 ;;\n\
    --family) cands=( $( tekmerion __complete family \"$cur\" 2>/dev/null ) ); COMPREPLY=( $(compgen -W \"${{cands[*]}}\" -- \"$cur\") ); return 0 ;;\n\
    --op) cands=( $( tekmerion __complete op \"$cur\" 2>/dev/null ) ); COMPREPLY=( $(compgen -W \"${{cands[*]}}\" -- \"$cur\") ); return 0 ;;\n\
    completion|completions) COMPREPLY=( $(compgen -W \"bash zsh fish\" -- \"$cur\") ); return 0 ;;\n\
    config) COMPREPLY=( $(compgen -W \"show\" -- \"$cur\") ); return 0 ;;\n\
    schema) cands=( $( tekmerion __complete schema \"$cur\" 2>/dev/null ) ); COMPREPLY=( $(compgen -W \"${{cands[*]}}\" -- \"$cur\") ); return 0 ;;\n\
    runs) COMPREPLY=( $(compgen -W \"list inspect status wait events explain resume replay compare stop\" -- \"$cur\") ); return 0 ;;\n\
    evidence) COMPREPLY=( $(compgen -W \"inspect export\" -- \"$cur\") ); return 0 ;;\n\
    coverage) COMPREPLY=( $(compgen -W \"--group-by obstruction arithmetic-family --opportunities --format\" -- \"$cur\") ); return 0 ;;\n\
    diff) COMPREPLY=( $(compgen -W \"--against HEAD --format --json --summary --fields\" -- \"$cur\") ); return 0 ;;\n\
  esac\n\
  if [[ ${{COMP_CWORD}} -eq 1 ]]; then\n\
    COMPREPLY=( $(compgen -W \"$commands\" -- \"$cur\") )\n\
    return 0\n\
  fi\n\
  case \"$cmd\" in\n\
    verify|check|inspect|search|deps|explain|impact|evidence)\n\
      cands=( $( tekmerion __complete target \"$cur\" 2>/dev/null ) )\n\
      COMPREPLY=( $(compgen -W \"${{cands[*]}}\" -- \"$cur\") )\n\
      return 0 ;;\n\
    coverage)\n\
      cands=( $( tekmerion __complete family \"$cur\" 2>/dev/null ) )\n\
      COMPREPLY=( $(compgen -W \"${{cands[*]}} --arch --family --op --status --solver --provenance --construction --search --rows --group-by obstruction arithmetic-family --opportunities --format\" -- \"$cur\") )\n\
      return 0 ;;\n\
    runs)\n\
      if [[ \"${{COMP_WORDS[2]}}\" == inspect || \"${{COMP_WORDS[2]}}\" == resume || \"${{COMP_WORDS[2]}}\" == replay || \"${{COMP_WORDS[2]}}\" == stop || \"${{COMP_WORDS[2]}}\" == compare ]]; then\n\
        cands=( $( tekmerion __complete run \"$cur\" 2>/dev/null ) )\n\
        COMPREPLY=( $(compgen -W \"${{cands[*]}}\" -- \"$cur\") )\n\
        return 0\n\
      fi ;;\n\
    diff)\n\
      if [[ \"$prev\" == --against ]]; then COMPREPLY=( $(compgen -W \"HEAD\" -- \"$cur\") ); return 0; fi\n\
      cands=( $( tekmerion __complete run \"$cur\" 2>/dev/null ) )\n\
      COMPREPLY=( $(compgen -W \"${{cands[*]}}\" -- \"$cur\") )\n\
      return 0 ;;\n\
    evidence)\n\
      if [[ ${{COMP_CWORD}} -eq 2 ]]; then COMPREPLY=( $(compgen -W \"inspect export\" -- \"$cur\") ); return 0; fi\n\
      cands=( $( tekmerion __complete certificate \"$cur\" 2>/dev/null ) )\n\
      COMPREPLY=( $(compgen -W \"${{cands[*]}}\" -- \"$cur\") )\n\
      return 0 ;;\n\
    schema)\n\
      cands=( $( tekmerion __complete schema \"$cur\" 2>/dev/null ) )\n\
      COMPREPLY=( $(compgen -W \"${{cands[*]}}\" -- \"$cur\") )\n\
      return 0 ;;\n\
  esac\n\
  COMPREPLY=( $(compgen -W \"--format --json --verbose --quiet --kind --state-dir --repo --help\" -- \"$cur\") )\n\
}}\n\
complete -F _tekmerion_complete tekmerion\n",
            commands = command_list
        )),
        "zsh" => Ok(format!(
            "#compdef tekmerion\n\
# tekmerion zsh completion (generated by `tekmerion completion zsh`)\n\
# Contextual candidates come from the internal helper `tekmerion __complete`.\n\
_tekmerion_dynamic() {{\n\
  local kind=\"$1\"\n\
  local prefix=\"$2\"\n\
  local -a cands\n\
  cands=(${{(f)\"$(tekmerion __complete \"$kind\" \"$prefix\" 2>/dev/null)\"}})\n\
  _values \"$kind\" ${{cands[@]}}\n\
}}\n\
_tekmerion() {{\n\
  local -a commands\n\
  commands=(\n{cmds}\n  )\n\
  local cmd=\"${{words[2]}}\"\n\
  case \"${{words[CURRENT-1]}}\" in\n\
    --format) _values 'format' human json ndjson; return ;;\n\
    --kind) _values 'kind' auto certificate claim task evidence-bundle run; return ;;\n\
    --color) _values 'color' auto always never; return ;;\n\
    --theme) _values 'theme' default monochrome high-contrast; return ;;\n\
    --tree) _values 'tree' expanded compact collapsed; return ;;\n\
    --arch) _tekmerion_dynamic arch \"${{words[CURRENT]}}\"; return ;;\n\
    --family) _tekmerion_dynamic family \"${{words[CURRENT]}}\"; return ;;\n\
    --op) _tekmerion_dynamic op \"${{words[CURRENT]}}\"; return ;;\n\
  esac\n\
  case \"$cmd\" in\n\
    verify|check|inspect|search|deps|explain|impact|evidence) _tekmerion_dynamic target \"${{words[CURRENT]}}\"; return ;;\n\
    completion|completions) _values 'shell' bash zsh fish; return ;;\n\
    config) _values 'subcommand' show; return ;;\n\
    schema) _tekmerion_dynamic schema \"${{words[CURRENT]}}\"; return ;;\n\
    diff) _values 'option' --against HEAD --format --json --summary --fields; return ;;\n\
    evidence)\n\
      case \"${{words[3]}}\" in\n\
        inspect|export) _tekmerion_dynamic certificate \"${{words[CURRENT]}}\"; return ;;\n\
        *) _values 'subcommand' inspect export; return ;;\n\
      esac ;;\n\
    coverage) _values 'option' --group-by --opportunities --arch --family --op --status --solver --provenance --construction --search --rows; return ;;\n\
    runs)\n\
      case \"${{words[3]}}\" in\n\
        inspect|status|wait|events|explain|resume|replay|compare|stop) _tekmerion_dynamic run \"${{words[CURRENT]}}\"; return ;;\n\
        *) _values 'subcommand' list inspect status wait events explain resume replay compare stop; return ;;\n\
      esac ;;\n\
  esac\n\
  _arguments '-h[help]' '--help[help]' '-V[version]' '--version[version]' \\\n\
    '1:command:->cmd' '*::arg:->args'\n\
  case $state in\n\
    cmd) _describe 'command' commands ;;\n\
  esac\n\
}}\n\
_tekmerion \"$@\"\n",
            cmds = commands
                .iter()
                .map(|name| format!("    '{name}:{name} command'"))
                .collect::<Vec<_>>()
                .join("\n")
        )),
        "fish" => Ok(format!(
            "# tekmerion fish completion (generated by `tekmerion completion fish`)\n\
# Contextual candidates come from the internal helper `tekmerion __complete`.\n\
function __tekmerion_dynamic\n\
    set -l kind $argv[1]\n\
    set -l prefix $argv[2]\n\
    tekmerion __complete $kind $prefix 2>/dev/null\n\
end\n\
complete -c tekmerion -f -n '__fish_use_subcommand' -a '{commands}'\n\
complete -c tekmerion -f -n '__fish_seen_subcommand_from completion completions' -a 'bash zsh fish'\n\
complete -c tekmerion -f -n '__fish_seen_subcommand_from config' -a 'show'\n\
complete -c tekmerion -f -n '__fish_seen_subcommand_from schema' -a '(__tekmerion_dynamic schema (commandline -ct))'\n\
complete -c tekmerion -f -n '__fish_seen_subcommand_from verify check inspect search deps explain impact' -a '(__tekmerion_dynamic target (commandline -ct))'\n\
complete -c tekmerion -f -n '__fish_seen_subcommand_from evidence' -a 'inspect export (__tekmerion_dynamic certificate (commandline -ct))'\n\
complete -c tekmerion -f -n '__fish_seen_subcommand_from diff' -a '--against HEAD'\n\
complete -c tekmerion -f -n '__fish_seen_subcommand_from runs' -a 'list inspect status wait events explain resume replay compare stop (__tekmerion_dynamic run (commandline -ct))'\n\
complete -c tekmerion -f -n '__fish_seen_subcommand_from coverage' -a '(__tekmerion_dynamic family (commandline -ct)) --group-by obstruction arithmetic-family --opportunities'\n\
complete -c tekmerion -l arch -r -a '(__tekmerion_dynamic arch (commandline -ct))'\n\
complete -c tekmerion -l family -r -a '(__tekmerion_dynamic family (commandline -ct))'\n\
complete -c tekmerion -l op -r -a '(__tekmerion_dynamic op (commandline -ct))'\n\
complete -c tekmerion -l group-by -xa 'obstruction arithmetic-family'
complete -c tekmerion -l theme -x -a 'default monochrome high-contrast'
complete -c tekmerion -l tree -x -a 'expanded compact collapsed'
complete -c tekmerion -l tree-depth -x -a '1 2 3 4 5 6 7 8'
complete -c tekmerion -l tree-expand -x -a '1 2 3 4 5 6 7 8'\n\
complete -c tekmerion -l format -xa 'human json ndjson'\n\
complete -c tekmerion -l kind -xa 'auto certificate claim task evidence-bundle run'\n\
complete -c tekmerion -l color -xa 'auto always never'\n",
            commands = command_list
        )),
        other => Err(format!(
            "unsupported shell {other:?}; expected bash, zsh or fish"
        )),
    }
}

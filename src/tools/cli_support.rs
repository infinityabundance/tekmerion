//! Capability discovery, shell completion, historical stats and the overhead
//! benchmark command for the native Rust CLI (T11.130.2/.4/.9/.11).
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use crate::tools::cli_discovery;
use crate::tools::coverage;
use crate::tools::diagnostics;
use crate::tools::estimator::{evaluate_heldout, ProfileStore};
use crate::tools::execution_event::{
    derive_run_id, now_unix_ms, Confidence, ExecutionEvent, Phase, Progress, Resources, RunStore,
    DEFAULT_STATE_DIR, EVENT_QUEUE_CAPACITY, EXECUTION_EVENT_SCHEMA,
    EXECUTION_EVENT_SCHEMA_VERSION,
};
use crate::tools::json::{self, Json};
use crate::tools::observability::{ErrorClass, OutputFormat, Verdict, REPORT_SCHEMA};
use crate::tools::refcheck;
use crate::tools::sha256;
use crate::tools::verify::{TargetKind, TOOL_VERSION};

pub const CAPABILITIES_SCHEMA: &str = "tekmerion.capabilities-cli/1";

pub const COMMANDS: &[(&str, &str, &[&str])] = &[
    (
        "verify",
        "Verify a native certificate, task id, claim JSON file, or evidence-bundle manifest; emits live execution events plus a completion report.",
        &[
            "--kind <auto|certificate|claim|task|evidence-bundle>",
            "--format <human|json|ndjson>",
            "--json",
            "--ndjson",
            "--schema (applicable output schema reference)",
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
            "--presentation <compact|detailed|interactive>",
            "--profile <name>",
            "--config <path>",
        ],
    ),
    (
        "check",
        "Authoritative evidence/certificate/claim checking entry point; exact alias of `verify` (same execution path, verdict and exit codes).",
        &["<target>", "--format <human|json|ndjson>", "--json", "--ndjson", "--summary", "--fields <a,b>", "--detail <compact|full>", "--presentation <compact|detailed|interactive>", "--max-output-bytes <N>", "--output <path>", "--since <seq|nms|ns>", "--artifact-ref", "--explain", "--schema", "--non-interactive", "--offline", "--reproducible", "--jobs <1>", "--max-attempts <1>", "--kind <auto|certificate|claim|task|evidence-bundle>", "--state-dir <dir>", "--dry-run", "--plan"],
    ),
    (
        "explain",
        "Explain a committed failure/obstruction id (exact id or unique prefix) from research/failures; emits tekmerion.obstruction-explanation/1 with classification, honest unknowns and five-question diagnostic. --branch-dump <path> adds structural residual bitval/carry-chain classification and exact carry-column linear algebra from a committed branch dump.",
        &["<obstruction-id>", "--dependencies", "--branch-dump <path>", "--search <text>", "--format", "--json", "--ndjson", "--schema", "--summary", "--fields <a,b>", "--limit <N>", "--cursor <token>", "--detail <compact|full>", "--max-output-bytes <N>", "--output <path>", "--artifact-ref", "--non-interactive", "--offline", "--reproducible"],
    ),
    (
        "inspect",
        "Read-only inspection of a run id, native certificate, claim, evidence-bundle manifest or task metadata; refuses unsupported kinds.",
        &["--kind <auto|run|certificate|claim|evidence-bundle|task>", "<target>", "--events", "--replay", "--format <human|json|ndjson>", "--json", "--ndjson", "--schema", "--summary", "--fields <a,b>", "--detail <compact|full>", "--max-output-bytes <N>", "--output <path>", "--since <seq|nms|ns>", "--artifact-ref", "--non-interactive", "--offline", "--reproducible", "--state-dir <dir>"],
    ),
    (
        "status",
        "Read-only summary of environment (doctor), local run state, verification history and committed coverage status.",
        &["--format <human|json>", "--json", "--ndjson", "--schema", "--summary", "--fields <a,b>", "--detail <compact|full>", "--max-output-bytes <N>", "--output <path>", "--artifact-ref", "--non-interactive", "--offline", "--reproducible", "--state-dir <dir>", "--repo <dir>"],
    ),
    (
        "coverage",
        "Coverage dashboard over the real 279/898 Axis A ledger with filters, grouping (--group-by obstruction|arithmetic-family), ranked opportunities and HTML export.",
        &[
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
    ),
    (
        "runs",
        "Inspect the local run journal: list | inspect | status | wait | events | explain | resume | replay | compare | stop (run id, unique prefix, or deterministic latest/previous).",
        &["list", "inspect", "status", "wait", "events", "explain", "resume", "replay", "compare", "stop", "--timeout <ms|s>", "--critical-path", "--replay", "--events", "--format", "--json", "--ndjson", "--schema", "--summary", "--fields <a,b>", "--detail <compact|full>", "--max-output-bytes <N>", "--output <path>", "--limit <N>", "--cursor <token>", "--since <seq|elapsed|unix-ms>", "--artifact-ref", "--non-interactive", "--offline", "--reproducible"],
    ),
    (
        "diff",
        "Read-only comparison: `diff --against <ref>` compares workspace evidence/certificate state against git ref; `diff <a> <b>` compares two runs (runs compare).",
        &[
            "--against <ref>", "<run-id-a>", "<run-id-b>", "--format <human|json>", "--json",
            "--summary", "--fields <a,b>", "--max-output-bytes <N>", "--artifact-ref",
        ],
    ),
    (
        "impact",
        "Read-only impact/counterfactual query for a capability, lemma, assumption, evidence bundle/certificate or claim (established vs predicted).",
        &[
            "<artifact>", "--format <human|json>", "--json", "--summary", "--fields <a,b>",
            "--max-output-bytes <N>", "--artifact-ref",
        ],
    ),
    (
        "evidence",
        "Portable evidence inspect/export: integrity, requirements, assumptions, provenance, dependencies, offline recheck status and payload/reference.",
        &[
            "inspect <certificate-id-or-path>", "export <certificate-id-or-path>",
            "--format <human|json>", "--json", "--summary", "--fields <a,b>",
            "--max-output-bytes <N>", "--output <path>", "--artifact-ref",
        ],
    ),
    (
        "doctor",
        "Python-free environment/toolchain/repo/schema/data/state-dir diagnostics.",
        &["--format <human|json>", "--json", "--state-dir <dir>", "--repo <dir>"],
    ),
    (
        "completion",
        "Print a shell completion script for bash, zsh or fish.",
        &["bash|zsh|fish"],
    ),
    (
        "completions",
        "Alias of `completion`: print a shell completion script for bash, zsh or fish.",
        &["bash|zsh|fish"],
    ),
    (
        "capabilities",
        "List operations, flags, schemas, error classes, exit codes, domains, architectures, guarantees, limits, recovery options and trust boundary (native Rust; no Python).",
        &["--format <json|human>", "--json"],
    ),
    (
        "search",
        "Deterministic search over committed task ids, capability names, families, architectures and semantic classifications.",
        &["<query>", "--limit <n>", "--cursor <token>", "--format <human|json>", "--json", "--ndjson", "--schema", "--summary", "--fields <a,b>", "--detail <compact|full>", "--max-output-bytes <N>", "--output <path>", "--artifact-ref", "--non-interactive", "--offline", "--reproducible"],
    ),
    (
        "schema",
        "List committed schemas/*.json or show one schema by id or filename; unknown schemas fail closed with not-found.",
        &["list", "<id-or-filename>", "--schema <id-or-filename>", "--format <human|json>", "--json"],
    ),
    (
        "config",
        "Show project-local config, named profiles and environment diagnostics.",
        &["show", "--format <human|json>", "--config <path>", "--profile <name>"],
    ),
    (
        "stats",
        "Historical local run statistics from the state directory and execution profiles.",
        &["--format <human|json>", "--state-dir <dir>"],
    ),
    (
        "diagnostics",
        "Searchable diagnostics over committed failure records and the coverage ledger.",
        &["--search <text>", "--limit <n>", "--format <human|json>"],
    ),
    (
        "deps",
        "Proof/capability dependency exploration for a task id or capability name.",
        &["<task-id|capability>", "--format <human|json>"],
    ),
    (
        "bench",
        "Measure observability instrumentation overhead on a real committed certificate workload.",
        &["--iterations <n>", "--state-dir <dir>", "--fixture <path>"],
    ),
];

pub fn capabilities_json(repo_root: &Path) -> Json {
    let mut operations = Vec::new();
    for (name, summary, arguments) in COMMANDS {
        let mut item = BTreeMap::new();
        item.insert("name".into(), Json::Str((*name).to_string()));
        item.insert(
            "arguments".into(),
            Json::Arr(
                arguments
                    .iter()
                    .map(|a| Json::Str((*a).to_string()))
                    .collect(),
            ),
        );
        item.insert("summary".into(), Json::Str((*summary).to_string()));
        operations.push(Json::Obj(item));
    }
    let mut error_codes = Vec::new();
    for class in [
        ErrorClass::InvalidInput,
        ErrorClass::NotFound,
        ErrorClass::UnknownOperation,
        ErrorClass::Refused,
        ErrorClass::Unsupported,
        ErrorClass::Inconclusive,
        ErrorClass::Interrupted,
        ErrorClass::ResourceExhausted,
        ErrorClass::Internal,
    ] {
        error_codes.push(Json::Str(class.code().to_string()));
    }
    let mut exit_codes = BTreeMap::new();
    for (name, code) in [
        ("ok", 0),
        ("verified", 0),
        ("disproved", 1),
        ("invalid-input", 2),
        ("not-found", 3),
        ("unknown-operation", 4),
        ("unsupported", 5),
        ("inconclusive", 6),
        ("interrupted", 7),
        ("resource-exhausted", 8),
        ("internal-error", 70),
    ] {
        exit_codes.insert(name.to_string(), Json::Num(code as f64));
    }

    let expected_schemas = [
        (
            "tekmerion.execution-event/1",
            "schemas/tekmerion.execution-event.v1.json",
            "output",
        ),
        (
            "tekmerion.completion-report/1",
            "schemas/tekmerion.completion-report.v1.json",
            "output",
        ),
        (
            "tekmerion.runtime-estimate/1",
            "schemas/tekmerion.runtime-estimate.v1.json",
            "internal",
        ),
        (
            "tekmerion.execution-plan/1",
            "schemas/tekmerion.execution-plan.v1.json",
            "output",
        ),
        (
            "tekmerion.verification-plan/1",
            "schemas/tekmerion.verification-plan.v1.json",
            "output",
        ),
        (
            "tekmerion.run-profile/1",
            "schemas/tekmerion.run-profile.v1.json",
            "state",
        ),
        (
            "tekmerion.config/1",
            "schemas/tekmerion.config.v1.json",
            "input",
        ),
        (
            "tekmerion.coverage-dashboard/1",
            "schemas/tekmerion.coverage-dashboard.v1.json",
            "output",
        ),
        (
            "tekmerion.doctor/1",
            "schemas/tekmerion.doctor.v1.json",
            "output",
        ),
        (
            "tekmerion.capabilities-cli/1",
            "schemas/tekmerion.capabilities-cli.v1.json",
            "manifest",
        ),
        (
            "tekmerion.api-request/1",
            "schemas/tekmerion.api-request.v1.json",
            "input",
        ),
        (
            "tekmerion.api-response/1",
            "schemas/tekmerion.api-response.v1.json",
            "output",
        ),
        (
            "tekmerion.outcome-taxonomy/1",
            "schemas/tekmerion.outcome-taxonomy.v1.json",
            "taxonomy",
        ),
        (
            "tekmerion.cli-error/1",
            "schemas/tekmerion.cli-error.v1.json",
            "output",
        ),
        (
            "tekmerion.diagnostic/1",
            "schemas/tekmerion.diagnostic.v1.json",
            "diagnostic",
        ),
        (
            "tekmerion.diagnostic-codes/1",
            "schemas/tekmerion.diagnostic-codes.v1.json",
            "table",
        ),
        (
            "tekmerion.obstruction-explanation/1",
            "schemas/tekmerion.obstruction-explanation.v1.json",
            "output",
        ),
        (
            "tekmerion.run-status/1",
            "schemas/tekmerion.run-status.v1.json",
            "output",
        ),
        (
            "tekmerion.run-wait/1",
            "schemas/tekmerion.run-wait.v1.json",
            "output",
        ),
        (
            "tekmerion.run-events/1",
            "schemas/tekmerion.run-events.v1.json",
            "output",
        ),
        (
            "tekmerion.run-explain/1",
            "schemas/tekmerion.run-explain.v1.json",
            "output",
        ),
        (
            "tekmerion.critical-path/1",
            "schemas/tekmerion.critical-path.v1.json",
            "output",
        ),
        (
            "tekmerion.execution-reuse/1",
            "schemas/tekmerion.execution-reuse.v1.json",
            "output",
        ),
        (
            "tekmerion.request-fingerprint/1",
            "schemas/tekmerion.request-fingerprint.v1.json",
            "state",
        ),
        (
            "tekmerion.evidence-diff/1",
            "schemas/tekmerion.evidence-diff.v1.json",
            "output",
        ),
        (
            "tekmerion.evidence-impact/1",
            "schemas/tekmerion.evidence-impact.v1.json",
            "output",
        ),
        (
            "tekmerion.evidence-portable/1",
            "schemas/tekmerion.evidence-portable.v1.json",
            "output",
        ),
        (
            "tekmerion.cli-quality/1",
            "schemas/tekmerion.cli-quality.v1.json",
            "output",
        ),
        (
            "tekmerion.cli-scorecard/1",
            "schemas/tekmerion.cli-scorecard.v1.json",
            "output",
        ),
        (
            "tekmerion.agent-usability/1",
            "schemas/tekmerion.agent-usability.v1.json",
            "output",
        ),
        (
            "tekmerion.run-prune/1",
            "schemas/tekmerion.run-prune.v1.json",
            "output",
        ),
        (
            "tekmerion.help/1",
            "schemas/tekmerion.help.v1.json",
            "output",
        ),
        (
            "tekmerion.search/1",
            "schemas/tekmerion.search.v1.json",
            "output",
        ),
        (
            "tekmerion.status/1",
            "schemas/tekmerion.status.v1.json",
            "output",
        ),
        (
            "tekmerion.inspect/1",
            "schemas/tekmerion.inspect.v1.json",
            "output",
        ),
        (
            "tekmerion.schema-list/1",
            "schemas/tekmerion.schema-list.v1.json",
            "output",
        ),
    ];
    let mut schemas = Vec::new();
    for (id, relative, role) in expected_schemas {
        let path = repo_root.join(relative);
        let parsed = fs::read(&path)
            .ok()
            .and_then(|bytes| json::parse(&bytes).ok());
        let present = parsed.is_some();
        let actual_id = parsed
            .as_ref()
            .and_then(|value| value.get("$id"))
            .and_then(Json::as_str)
            .unwrap_or("");
        let matches = present && actual_id == id;
        let mut item = BTreeMap::new();
        item.insert("id".into(), Json::Str(id.to_string()));
        item.insert("path".into(), Json::Str((*relative).to_string()));
        item.insert("role".into(), Json::Str(role.to_string()));
        item.insert("present".into(), Json::Bool(present));
        item.insert("matches_canonical".into(), Json::Bool(matches));
        schemas.push(Json::Obj(item));
    }

    let mut authority = BTreeMap::new();
    authority.insert(
        "implementation".into(),
        Json::Str("native-rust".to_string()),
    );
    authority.insert("python_invoked".into(), Json::Bool(false));
    authority.insert(
        "runtime_dependencies".into(),
        Json::Arr(vec![
            Json::Str("std".to_string()),
            Json::Str("sha2".to_string()),
            Json::Str("libc".to_string()),
        ]),
    );
    authority.insert(
        "verdict_path".into(),
        Json::Str(
            "crate::native::check / crate::native::lrat::check (via refcheck::diagnose)"
                .to_string(),
        ),
    );
    authority.insert("observability_on_verdict_path".into(), Json::Bool(false));
    authority.insert("read_only_default".into(), Json::Bool(true));
    authority.insert("network".into(), Json::Bool(false));
    authority.insert("tool_version".into(), Json::Str(TOOL_VERSION.to_string()));
    authority.insert(
        "capabilities_schema_path".into(),
        Json::Str(cli_discovery::CAPABILITIES_CLI_SCHEMA_PATH.to_string()),
    );
    authority.insert(
        "operations_native".into(),
        Json::Arr(vec![
            Json::Str("certificate verification (native checker)".to_string()),
            Json::Str("claim assessment (native Rust semantics for all 7 tekmerion.claim/1 kinds; no Python invoked)".to_string()),
            Json::Str("task metadata summary (read-only committed ledgers)".to_string()),
            Json::Str("obstruction explain (committed failure records)".to_string()),
            Json::Str("coverage dashboard (committed Axis A data)".to_string()),
            Json::Str("doctor / runs / journal / estimator / completion".to_string()),
            Json::Str("frontier self-discovery / schema listing / detached search (committed ledgers only)".to_string()),
            Json::Str("status summary (doctor + local run state + committed coverage)".to_string()),
            Json::Str("inspect (run journal, native certificate diagnostics, claim metadata, evidence-bundle manifest)".to_string()),
            Json::Str("diff (minimal run-to-run compare; deeper diff deferred to T11.133.9)".to_string()),
        ]),
    );
    authority.insert("porting_blockers".into(), Json::Arr(Vec::new()));

    let mut trust = BTreeMap::new();
    trust.insert("kind".into(), Json::Str("native-rust-cli".to_string()));
    trust.insert(
        "presentation_cannot_change_verdict".into(),
        Json::Bool(true),
    );
    trust.insert("renderer_failure_contained".into(), Json::Bool(true));
    trust.insert("tcb_expansion".into(), Json::Bool(false));
    trust.insert(
        "telemetry_authority".into(),
        Json::Str(
            "executed phase results and /proc measurements only; null when unavailable".to_string(),
        ),
    );
    trust.insert("suggestions_are_evidence".into(), Json::Bool(false));
    trust.insert("promotion".into(), Json::Str("none".to_string()));
    trust.insert("network".into(), Json::Bool(false));
    trust.insert("python_runtime".into(), Json::Bool(false));

    let mut event = BTreeMap::new();
    event.insert(
        "schema".into(),
        Json::Str(EXECUTION_EVENT_SCHEMA.to_string()),
    );
    event.insert(
        "schema_version".into(),
        Json::Num(EXECUTION_EVENT_SCHEMA_VERSION as f64),
    );
    event.insert(
        "phases".into(),
        Json::Arr(
            Phase::ALL_PROOF
                .iter()
                .map(|phase| Json::Str(phase.as_str().to_string()))
                .collect(),
        ),
    );
    event.insert(
        "event_queue_capacity".into(),
        Json::Num(EVENT_QUEUE_CAPACITY as f64),
    );
    event.insert(
        "confidence_labels".into(),
        Json::Arr(
            [
                Confidence::Learning,
                Confidence::Low,
                Confidence::Moderate,
                Confidence::High,
                Confidence::Indeterminate,
                Confidence::Unavailable,
            ]
            .iter()
            .map(|c| Json::Str(c.as_str().to_string()))
            .collect(),
        ),
    );
    event.insert(
        "verdict_enum".into(),
        Json::Arr(
            [
                Verdict::Verified,
                Verdict::Disproved,
                Verdict::Unsupported,
                Verdict::Inconclusive,
                Verdict::Interrupted,
                Verdict::ResourceExhausted,
                Verdict::InternalError,
            ]
            .iter()
            .map(|v| Json::Str(v.as_str().to_string()))
            .collect(),
        ),
    );
    event.insert("report_schema".into(), Json::Str(REPORT_SCHEMA.to_string()));
    event.insert(
        "default_state_dir".into(),
        Json::Str(DEFAULT_STATE_DIR.to_string()),
    );
    event.insert("refresh_cap_hz".into(), Json::Num(12.0));

    let mut map = BTreeMap::new();
    map.insert(
        "api_version".into(),
        Json::Str("1.3.0+rust-cli".to_string()),
    );
    map.insert("operations".into(), Json::Arr(operations));
    map.insert("error_codes".into(), Json::Arr(error_codes));
    map.insert("exit_codes".into(), Json::Obj(exit_codes));
    map.insert("authority".into(), Json::Obj(authority));
    map.insert("schemas".into(), Json::Arr(schemas));
    map.insert("trust_boundary".into(), Json::Obj(trust));
    map.insert(
        "capabilities_schema".into(),
        Json::Str(CAPABILITIES_SCHEMA.to_string()),
    );
    map.insert("observability_contract".into(), Json::Obj(event));
    // The existing canonical capabilities schema (tekmerion.capabilities-result.v1.json)
    // forbids additional top-level properties. Keep the reserved contract in
    // `authority` instead so the document still validates against that schema.
    let observability = map.remove("observability_contract");
    let capabilities_schema = map.remove("capabilities_schema");
    if let (Some(Json::Obj(authority)), Some(obs), Some(schema)) =
        (map.get_mut("authority"), observability, capabilities_schema)
    {
        authority.insert("observability_contract".into(), obs);
        authority.insert("capabilities_schema".into(), schema);
    }
    map.insert("diagnostic_codes".into(), diagnostics::table_json());
    map.insert(
        "ai_contract".into(),
        crate::tools::cli_contract::ai_contract_json(),
    );
    map.insert(
        "outcome_taxonomy".into(),
        crate::tools::cli_contract::taxonomy_json(),
    );
    for (key, value) in cli_discovery::manifest_extension(repo_root) {
        map.insert(key, value);
    }
    Json::Obj(map)
}

pub fn render_capabilities_human() -> String {
    let mut out = String::new();
    out.push_str(&format!("tekmerion {TOOL_VERSION} — native Rust CLI\n"));
    for (name, summary, args) in COMMANDS {
        out.push_str(&format!("  {name}: {summary}\n"));
        if !args.is_empty() {
            out.push_str(&format!("    options/args: {}\n", args.join(" ")));
        }
    }
    out.push_str("exit codes: verified/ok=0 disproved=1 invalid=2 not-found=3 unknown-command=4 unsupported/refused=5 inconclusive=6 interrupted=7 resource-exhausted=8 internal=70\n");
    out.push_str("ai-native flags: --json --ndjson --schema --summary --fields <a,b> --detail <compact|full> --presentation <compact|detailed|interactive> --max-output-bytes <N> --output <path> --limit <N> --cursor <token> --since <seq|time> --artifact-ref --non-interactive --offline --reproducible --jobs <1> --max-attempts <1> --explain\n");
    out.push_str("outcome classes: VERIFIED, REUSED (reused_from set; no checker executed this run; refused at admission/sealed/reserve/census), CONDITIONAL (reserved, producible=false), DISPROVED, INCONCLUSIVE, UNSUPPORTED, RESOURCE_EXHAUSTED, INTERRUPTED, INVALID_EVIDENCE, INVALID_INPUT, INTERNAL_ERROR (schema tekmerion.outcome-taxonomy/1)\n");
    out.push_str("diagnostic codes: stable TKM-Exxxx (errors/reasons) and TKM-Oxxxx (outcomes/obstruction classes); structured errors, explain output and completion reports answer what happened, where, why, what remains valid and what to do next (table: tekmerion.diagnostic-codes/1)\n");
    out.push_str("schemas: schemas/tekmerion.execution-event.v1.json, completion-report, runtime-estimate, execution-plan, verification-plan, run-profile, config, coverage-dashboard, doctor, capabilities-cli, api-request, api-response, outcome-taxonomy, cli-error, diagnostic, diagnostic-codes, obstruction-explanation, run-status, run-wait, run-events, run-explain, critical-path, execution-reuse, request-fingerprint, evidence-diff, evidence-impact, evidence-portable, run-prune, agent-usability\n");
    out
}

pub fn completion_script(shell: &str) -> Result<String, String> {
    let commands: Vec<&str> = COMMANDS.iter().map(|(name, _, _)| *name).collect();
    cli_discovery::generate_completion_script(shell, &commands)
}

pub fn stats_json(store: &RunStore) -> Result<Json, String> {
    let runs = store.list_runs()?;
    let mut by_status: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_verdict: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_kind: BTreeMap<String, u64> = BTreeMap::new();
    let mut total_duration_ms = 0.0f64;
    let mut with_result = 0u64;
    for (meta, paths) in &runs {
        *by_status.entry(meta.status.clone()).or_insert(0) += 1;
        *by_kind.entry(meta.target_kind.clone()).or_insert(0) += 1;
        if let Some(verdict) = &meta.verdict {
            *by_verdict.entry(verdict.clone()).or_insert(0) += 1;
        }
        if let Ok(Some(result)) = store.read_result(paths) {
            with_result += 1;
            if let Some(Json::Num(duration)) = result.get("duration_ms") {
                total_duration_ms += duration;
            }
        }
    }
    let profiles = ProfileStore::load(&store.profiles_path()).unwrap_or_default();
    let profile_items = profiles.schedule_summary();
    let total_samples: u64 = profiles
        .profiles
        .values()
        .map(|profile| profile.samples.len() as u64)
        .sum();
    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str("tekmerion.stats/1".to_string()));
    map.insert(
        "state_dir".into(),
        Json::Str(store.root.to_string_lossy().into_owned()),
    );
    let mut run_stats = BTreeMap::new();
    run_stats.insert("total".into(), Json::Num(runs.len() as f64));
    run_stats.insert("with_result".into(), Json::Num(with_result as f64));
    run_stats.insert(
        "total_duration_ms".into(),
        Json::Num((total_duration_ms * 1000.0).round() / 1000.0),
    );
    run_stats.insert(
        "by_status".into(),
        Json::Obj(
            by_status
                .iter()
                .map(|(k, v)| (k.clone(), Json::Num(*v as f64)))
                .collect(),
        ),
    );
    run_stats.insert(
        "by_verdict".into(),
        Json::Obj(
            by_verdict
                .iter()
                .map(|(k, v)| (k.clone(), Json::Num(*v as f64)))
                .collect(),
        ),
    );
    run_stats.insert(
        "by_target_kind".into(),
        Json::Obj(
            by_kind
                .iter()
                .map(|(k, v)| (k.clone(), Json::Num(*v as f64)))
                .collect(),
        ),
    );
    map.insert("runs".into(), Json::Obj(run_stats));
    map.insert("profiles".into(), Json::Arr(profile_items));
    map.insert("profile_samples".into(), Json::Num(total_samples as f64));
    map.insert("calibration_evaluation".into(), evaluate_heldout(&profiles));
    Ok(Json::Obj(map))
}

pub fn render_stats_human(stats: &Json) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "state_dir: {}\n",
        stats.get("state_dir").and_then(Json::as_str).unwrap_or("")
    ));
    if let Some(runs) = stats.get("runs") {
        out.push_str(&format!(
            "runs: total={} with_result={} total_duration_ms={}\n",
            runs.get("total")
                .map(coverage::json_display)
                .unwrap_or_default(),
            runs.get("with_result")
                .map(coverage::json_display)
                .unwrap_or_default(),
            runs.get("total_duration_ms")
                .map(coverage::json_display)
                .unwrap_or_default()
        ));
        for key in ["by_status", "by_verdict", "by_target_kind"] {
            if let Some(obj) = runs.get(key).and_then(Json::as_obj) {
                let parts: Vec<String> = obj
                    .iter()
                    .map(|(k, v)| format!("{k}={}", coverage::json_display(v)))
                    .collect();
                out.push_str(&format!("  {key}: {}\n", parts.join(" ")));
            }
        }
    }
    if let Some(Json::Arr(profiles)) = stats.get("profiles") {
        out.push_str(&format!("profiles ({}):\n", profiles.len()));
        for profile in profiles {
            out.push_str(&format!(
                "  {} samples={} success={} failure={} calibration={}\n",
                profile.get("key").and_then(Json::as_str).unwrap_or("?"),
                profile
                    .get("samples")
                    .map(coverage::json_display)
                    .unwrap_or_default(),
                profile
                    .get("successes")
                    .map(coverage::json_display)
                    .unwrap_or_default(),
                profile
                    .get("failures")
                    .map(coverage::json_display)
                    .unwrap_or_default(),
                profile
                    .get("calibration_factor")
                    .map(coverage::json_display)
                    .unwrap_or_default()
            ));
        }
    }
    out
}

pub fn render_capabilities_note() -> String {
    "see `tekmerion capabilities --format json` for the machine-readable contract".to_string()
}

/// Overhead benchmark: compare uninstrumented `refcheck::diagnose` against the
/// same native stages with execution-event construction + real `/proc` resource
/// sampling + NDJSON journal append (the instrumentation the CLI adds).
pub fn benchmark_overhead(
    fixture: &Path,
    iterations: u32,
    state_dir: &Path,
) -> Result<Json, String> {
    if !fixture.is_file() {
        return Err(format!(
            "benchmark fixture not found: {}",
            fixture.display()
        ));
    }
    let bytes = fs::read(fixture).map_err(|error| error.to_string())?;
    let fixture_sha = sha256::hex(&bytes);
    let iterations = iterations.max(1);
    // Warm up the filesystem and code paths once.
    let warm = refcheck::diagnose(fixture);
    if !warm.accepted() {
        return Err(format!(
            "benchmark fixture {} is not accepted by the native checker: {}",
            fixture.display(),
            warm.verdict()
        ));
    }
    let bench_dir = state_dir.join(format!("bench-{}-{}", std::process::id(), now_unix_ms()));
    fs::create_dir_all(&bench_dir).map_err(|error| error.to_string())?;
    let journal_path = bench_dir.join("events.ndjson");

    let mut plain_ms = Vec::new();
    let mut instrumented_ms = Vec::new();
    let mut journal = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&journal_path)
        .map_err(|error| format!("cannot open benchmark journal: {error}"))?;
    let mut line = String::with_capacity(512);
    // Warm up both paths once (code, fixture pages, /proc read, journal write)
    // without recording a timing.
    let _ = bench_plain_pass(fixture)?;
    let _ = bench_instrumented_pass(fixture, &fixture_sha, u32::MAX, &mut journal, &mut line)?;
    for iteration in 0..iterations {
        // Alternate order so slow drift in host load or CPU frequency does not
        // bias one side of the comparison.
        if iteration % 2 == 0 {
            plain_ms.push(bench_plain_pass(fixture)?);
            instrumented_ms.push(bench_instrumented_pass(
                fixture,
                &fixture_sha,
                iteration,
                &mut journal,
                &mut line,
            )?);
        } else {
            instrumented_ms.push(bench_instrumented_pass(
                fixture,
                &fixture_sha,
                iteration,
                &mut journal,
                &mut line,
            )?);
            plain_ms.push(bench_plain_pass(fixture)?);
        }
    }
    let _ = journal.flush();
    let _ = fs::remove_dir_all(&bench_dir);

    let summarize = |values: &mut Vec<f64>| -> (f64, f64, f64, f64) {
        values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n = values.len();
        let mean = values.iter().sum::<f64>() / n as f64;
        let median = if n % 2 == 1 {
            values[n / 2]
        } else {
            (values[n / 2 - 1] + values[n / 2]) / 2.0
        };
        (mean, median, values[0], values[n - 1])
    };
    let (plain_mean, plain_median, plain_min, plain_max) = summarize(&mut plain_ms);
    let (inst_mean, inst_median, inst_min, inst_max) = summarize(&mut instrumented_ms);
    let overhead_mean_pct = if plain_mean > 0.0 {
        ((inst_mean - plain_mean) / plain_mean) * 100.0
    } else {
        0.0
    };
    let overhead_median_pct = if plain_median > 0.0 {
        ((inst_median - plain_median) / plain_median) * 100.0
    } else {
        0.0
    };
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        Json::Str("tekmerion.benchmark/1".to_string()),
    );
    map.insert(
        "fixture".into(),
        Json::Str(fixture.to_string_lossy().into_owned()),
    );
    map.insert("fixture_bytes".into(), Json::Num(bytes.len() as f64));
    map.insert("fixture_sha256".into(), Json::Str(fixture_sha));
    map.insert("iterations".into(), Json::Num(iterations as f64));
    map.insert(
        "workload".into(),
        Json::Str(
            "refcheck::diagnose over the committed sub_add_64 certificate (9 native stages, CNF/encoding/LRAT replay)"
                .to_string(),
        ),
    );
    let make_stats = |mean: f64, median: f64, min: f64, max: f64| -> Json {
        let mut item = BTreeMap::new();
        item.insert("mean_ms".into(), Json::Num(round3(mean)));
        item.insert("median_ms".into(), Json::Num(round3(median)));
        item.insert("min_ms".into(), Json::Num(round3(min)));
        item.insert("max_ms".into(), Json::Num(round3(max)));
        Json::Obj(item)
    };
    map.insert(
        "uninstrumented".into(),
        make_stats(plain_mean, plain_median, plain_min, plain_max),
    );
    map.insert(
        "instrumented".into(),
        make_stats(inst_mean, inst_median, inst_min, inst_max),
    );
    map.insert(
        "instrumentation".into(),
        Json::Str(
            "execution-event construction + canonical NDJSON encode + append to events.ndjson + /proc/self/status VmRSS/VmHWM/VmSize sampling capped at 10 Hz per stage"
                .to_string(),
        ),
    );
    map.insert(
        "overhead_mean_percent".into(),
        Json::Num(round3(overhead_mean_pct)),
    );
    map.insert(
        "overhead_median_percent".into(),
        Json::Num(round3(overhead_median_pct)),
    );
    map.insert("target_percent".into(), Json::Num(1.0));
    map.insert("meets_target".into(), Json::Bool(overhead_mean_pct < 1.0));
    map.insert(
        "note".into(),
        Json::Str(
            "measured wall-clock overhead on this host; single-threaded, one process; no numbers are estimated"
                .to_string(),
        ),
    );
    Ok(Json::Obj(map))
}

fn bench_plain_pass(fixture: &Path) -> Result<f64, String> {
    let start = Instant::now();
    let report = refcheck::diagnose(fixture);
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    if !report.accepted() {
        return Err(format!(
            "benchmark run unexpectedly refused: {}",
            report.verdict()
        ));
    }
    Ok(elapsed)
}

fn bench_instrumented_pass(
    fixture: &Path,
    fixture_sha: &str,
    iteration: u32,
    journal: &mut fs::File,
    line: &mut String,
) -> Result<f64, String> {
    let start = Instant::now();
    let run_id = format!("bench-{iteration}");
    let correlation_id = derive_run_id(fixture_sha, now_unix_ms(), std::process::id());
    let mut sequence = 0u64;
    let mut resource_sampler = crate::tools::proc::ResourceSampler::new();
    let instrumented_report = refcheck::diagnose_with_control(fixture, |stage_result| {
        let completed = sequence + 1;
        let event = ExecutionEvent {
            schema_version: EXECUTION_EVENT_SCHEMA_VERSION,
            event: "phase.completed".to_string(),
            run_id: run_id.clone(),
            correlation_id: correlation_id.clone(),
            sequence,
            phase: stage_phase_for_bench(stage_result.stage)
                .as_str()
                .to_string(),
            obligation_id: stage_result.step_id.map(|id| format!("step:{id}")),
            target: Some(fixture.to_string_lossy().into_owned()),
            elapsed_ms: stage_result.millis(),
            progress: Progress::measured(
                completed,
                refcheck::Stage::ALL.len() as u64,
                "stage",
                "benchmark",
            ),
            eta: crate::tools::execution_event::Eta::unavailable("benchmark"),
            resources: {
                let (sample, age) = resource_sampler.sample();
                Resources::from_sample(sample, age)
            },
            metrics: BTreeMap::new(),
            error: None,
            detail: Some(stage_result.detail.clone()),
        };
        sequence += 1;
        line.clear();
        event.write_ndjson_into(line);
        line.push('\n');
        let _ = journal.write_all(line.as_bytes());
        true
    });
    if !instrumented_report.accepted() {
        return Err(format!(
            "instrumented benchmark run unexpectedly refused: {}",
            instrumented_report.verdict()
        ));
    }
    Ok(start.elapsed().as_secs_f64() * 1000.0)
}

fn stage_phase_for_bench(stage: refcheck::Stage) -> Phase {
    match stage {
        refcheck::Stage::Read | refcheck::Stage::Parse => Phase::LoadSemantics,
        refcheck::Stage::Digests => Phase::ResolveDependencies,
        refcheck::Stage::Cnf | refcheck::Stage::Encoding => Phase::ConstructCertificate,
        refcheck::Stage::LratGrammar | refcheck::Stage::LratAccept => Phase::DischargeObligations,
        refcheck::Stage::Root | refcheck::Stage::Result => Phase::IndependentVerification,
    }
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

pub fn target_kind_name(kind: TargetKind) -> &'static str {
    kind.as_str()
}

pub fn format_name(format: OutputFormat) -> &'static str {
    format.as_str()
}

pub fn print_verify_html(report_json: &Json) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>Tekmerion verification report</title>");
    out.push_str("<style>body{font-family:system-ui,sans-serif;margin:2rem;color:#222}pre{background:#f2f2f2;padding:1rem;overflow:auto}</style></head><body>\n");
    out.push_str(&format!(
        "<h1>Tekmerion verification report: {}</h1>\n",
        report_json
            .get("verdict")
            .and_then(Json::as_str)
            .unwrap_or("?")
    ));
    out.push_str(&format!(
        "<pre>{}</pre>\n",
        html_escape(&json::encode(report_json))
    ));
    out.push_str("</body></html>\n");
    out
}

fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_validate_against_existing_capabilities_schema() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let doc = capabilities_json(repo);
        let schema_path = repo.join("schemas/tekmerion.capabilities-result.v1.json");
        crate::tools::schema_validate::validate_file(&schema_path, &doc)
            .expect("capabilities json validates against the existing schema");
    }

    #[test]
    fn completion_scripts_are_generated_for_three_shells() {
        for shell in ["bash", "zsh", "fish"] {
            let script = completion_script(shell).unwrap();
            assert!(script.contains("tekmerion"));
            assert!(script.contains("verify"));
            assert!(script.contains("coverage"));
        }
        assert!(completion_script("nope").is_err());
    }

    #[test]
    fn benchmark_reports_real_measurements() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let fixture = repo.join("tests/fixtures/native/sub_add_64.cert");
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-bench-test-{}-{}",
            std::process::id(),
            now_unix_ms()
        ));
        let doc = benchmark_overhead(&fixture, 2, &dir).expect("benchmark");
        assert_eq!(
            doc.get("iterations").and_then(|v| match v {
                Json::Num(n) => Some(*n as u32),
                _ => None,
            }),
            Some(2)
        );
        assert!(doc.get("uninstrumented").is_some());
        assert!(doc.get("instrumented").is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}

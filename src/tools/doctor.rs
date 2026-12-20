//! `tekmerion doctor`: python-free environment, toolchain, schema, data and
//! state-dir diagnostics (T11.130.4/.9). **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::tools::claim::{
    CLAIM_SCHEMA, NATIVE_FULL_KINDS, NATIVE_PARTIAL_KINDS, PORTING_BLOCKED_KINDS,
};
use crate::tools::coverage;
use crate::tools::execution_event::{
    Eta, ExecutionEvent, Progress, Resources, EXECUTION_EVENT_SCHEMA,
    EXECUTION_EVENT_SCHEMA_VERSION,
};
use crate::tools::json::{self, Json};
use crate::tools::proc;
use crate::tools::schema_validate;
use crate::tools::verify::TOOL_VERSION;

pub const DOCTOR_SCHEMA: &str = "tekmerion.doctor/1";

struct Check {
    name: &'static str,
    status: &'static str, // ok | warn | fail
    detail: String,
    data: Option<Json>,
}

impl Check {
    fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("name".into(), Json::Str(self.name.to_string()));
        map.insert("status".into(), Json::Str(self.status.to_string()));
        map.insert("detail".into(), Json::Str(self.detail.clone()));
        if let Some(data) = &self.data {
            map.insert("data".into(), data.clone());
        }
        Json::Obj(map)
    }
}

fn format_bytes_gb(bytes: u64) -> f64 {
    (bytes as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0
}

pub fn doctor_json(repo_root: &Path, state_dir: &Path) -> Json {
    let mut checks: Vec<Check> = Vec::new();

    // 1. Runtime identity (native Rust; no Python).
    let mut runtime = BTreeMap::new();
    runtime.insert("os".into(), Json::Str(std::env::consts::OS.to_string()));
    runtime.insert("arch".into(), Json::Str(std::env::consts::ARCH.to_string()));
    runtime.insert("tool_version".into(), Json::Str(TOOL_VERSION.to_string()));
    runtime.insert(
        "implementation".into(),
        Json::Str("native-rust".to_string()),
    );
    runtime.insert("python_invoked".into(), Json::Bool(false));
    checks.push(Check {
        name: "runtime",
        status: "ok",
        detail: format!(
            "{} {}; native Rust CLI; Python is not invoked or required",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
        data: Some(Json::Obj(runtime)),
    });

    // 2. Repository root.
    let repo_exists = repo_root.is_dir();
    let cargo_toml = repo_root.join("Cargo.toml").is_file();
    checks.push(Check {
        name: "repo_root",
        status: if repo_exists && cargo_toml {
            "ok"
        } else {
            "fail"
        },
        detail: format!("{} (Cargo.toml present: {cargo_toml})", repo_root.display()),
        data: None,
    });

    // 3. Coverage ledger data and consistency.
    match coverage::load_rows(repo_root) {
        Ok(rows) => {
            let rows_accepted = rows
                .iter()
                .filter(|r| r.status == "official_accepted")
                .count();
            let rows_unsupported = rows.iter().filter(|r| r.status == "unsupported").count();
            let summary_path = repo_root.join(coverage::COVERAGE_SUMMARY);
            match fs::read(&summary_path)
                .ok()
                .and_then(|bytes| json::parse(&bytes).ok())
            {
                Some(summary) => {
                    let total = summary.get("total").and_then(json_num_u64);
                    let accepted = summary.get("official_accepted").and_then(json_num_u64);
                    let unsupported = summary.get("unsupported").and_then(json_num_u64);
                    let consistent = total == Some(rows.len() as u64)
                        && accepted == Some(rows_accepted as u64)
                        && unsupported == Some(rows_unsupported as u64);
                    let mut data = BTreeMap::new();
                    data.insert("rows".into(), Json::Num(rows.len() as f64));
                    data.insert(
                        "summary_total".into(),
                        total.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null),
                    );
                    data.insert(
                        "summary_accepted".into(),
                        accepted.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null),
                    );
                    data.insert(
                        "summary_unsupported".into(),
                        unsupported
                            .map(|n| Json::Num(n as f64))
                            .unwrap_or(Json::Null),
                    );
                    data.insert("consistent".into(), Json::Bool(consistent));
                    checks.push(Check {
                        name: "data.coverage",
                        status: if consistent { "ok" } else { "fail" },
                        detail: format!(
                            "coverage.csv rows={} accepted={} unsupported={}; summary total={:?} accepted={:?} unsupported={:?}; consistent={consistent}",
                            rows.len(),
                            rows_accepted,
                            rows_unsupported,
                            total,
                            accepted,
                            unsupported
                        ),
                        data: Some(Json::Obj(data)),
                    });
                }
                None => checks.push(Check {
                    name: "data.coverage_summary",
                    status: "fail",
                    detail: format!("cannot read/parse {}", summary_path.display()),
                    data: None,
                }),
            }
        }
        Err(error) => checks.push(Check {
            name: "data.coverage",
            status: "fail",
            detail: error,
            data: None,
        }),
    }

    // 4. Portfolio / frontier JSON.
    for (name, relative, size_limit_note) in [
        (
            "data.capability_portfolio",
            coverage::CAPABILITY_PORTFOLIO,
            "65 KB committed file",
        ),
        (
            "data.coverage_frontier",
            coverage::COVERAGE_FRONTIER,
            "2.7 MB committed file; parsed as JSON",
        ),
    ] {
        let path = repo_root.join(relative);
        match fs::read(&path) {
            Ok(bytes) => {
                match json::parse(&bytes) {
                    Ok(value) => {
                        let schema = value
                            .get("schema")
                            .and_then(Json::as_str)
                            .unwrap_or("(no schema field)")
                            .to_string();
                        checks.push(Check {
                        name,
                        status: "ok",
                        detail: format!("{relative}: {} bytes, valid JSON ({size_limit_note}), schema={schema}", bytes.len()),
                        data: None,
                    });
                    }
                    Err(error) => checks.push(Check {
                        name,
                        status: "fail",
                        detail: format!("{relative}: invalid JSON: {error}"),
                        data: None,
                    }),
                }
            }
            Err(error) => checks.push(Check {
                name,
                status: "fail",
                detail: format!("{relative}: {error}"),
                data: None,
            }),
        }
    }

    // 5. Failure store.
    let failure_index = repo_root.join("research/failures/index.json");
    match fs::read(&failure_index)
        .map_err(|error| error.to_string())
        .and_then(|bytes| json::parse(&bytes).map_err(|error| error.to_string()))
    {
        Ok(value) => {
            let counts = value.get("counts").cloned().unwrap_or(Json::Null);
            checks.push(Check {
                name: "data.failure_store",
                status: "ok",
                detail: format!(
                    "{} parsed; counts={}",
                    failure_index.display(),
                    json::encode(&counts)
                ),
                data: Some(counts),
            });
        }
        Err(error) => checks.push(Check {
            name: "data.failure_store",
            status: "fail",
            detail: format!("{}: {error}", failure_index.display()),
            data: None,
        }),
    }

    // 6. Claim fixtures.
    let claims_dir = repo_root.join("research/assessments/claims");
    let claim_files = fs::read_dir(&claims_dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.path().is_file())
                .count()
        })
        .unwrap_or(0);
    let claim_schema_ok = fs::read_dir(&claims_dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.path().is_file())
                .all(|entry| {
                    fs::read(entry.path())
                        .ok()
                        .and_then(|bytes| json::parse(&bytes).ok())
                        .and_then(|value| {
                            value
                                .get("schema")
                                .and_then(Json::as_str)
                                .map(|s| s == CLAIM_SCHEMA)
                        })
                        .unwrap_or(false)
                })
        })
        .unwrap_or(false);
    checks.push(Check {
        name: "data.claims",
        status: if claim_files > 0 && claim_schema_ok {
            "ok"
        } else {
            "warn"
        },
        detail: format!(
            "{} claim file(s) under {}; all schema {CLAIM_SCHEMA}: {claim_schema_ok}",
            claim_files,
            claims_dir.display()
        ),
        data: None,
    });

    // 7. Native fixtures.
    let fixture = repo_root.join("tests/fixtures/native/add_comm_8.cert");
    checks.push(Check {
        name: "data.fixtures",
        status: if fixture.is_file() { "ok" } else { "warn" },
        detail: format!(
            "{} present={}; sub_add_64.cert present={}",
            fixture.display(),
            fixture.is_file(),
            repo_root
                .join("tests/fixtures/native/sub_add_64.cert")
                .is_file()
        ),
        data: None,
    });

    // 8. Authority binaries.
    let binary_dir = repo_root.join("target/debug");
    let mut binaries = BTreeMap::new();
    let mut missing = Vec::new();
    for name in ["refcheck", "adjudicate", "cegis", "obligations"] {
        let path = binary_dir.join(name);
        let executable = path.is_file()
            && fs::metadata(&path)
                .map(|meta| meta.permissions().mode() & 0o111 != 0)
                .unwrap_or(false);
        binaries.insert(name.to_string(), Json::Bool(executable));
        if !executable {
            missing.push(name);
        }
    }
    checks.push(Check {
        name: "authority_binaries",
        status: if missing.is_empty() { "ok" } else { "warn" },
        detail: if missing.is_empty() {
            "target/debug/{refcheck,adjudicate,cegis,obligations} are present and executable".to_string()
        } else {
            format!(
                "missing/non-executable built binaries: {} (the native CLI uses library modules directly; build with `cargo build --offline --bin ...` if you need the standalone shims)",
                missing.join(", ")
            )
        },
        data: Some(Json::Obj(binaries)),
    });

    // 9. Schemas and schema validation.
    let schema_files = [
        (
            "execution-event",
            "schemas/tekmerion.execution-event.v1.json",
        ),
        (
            "completion-report",
            "schemas/tekmerion.completion-report.v1.json",
        ),
        (
            "runtime-estimate",
            "schemas/tekmerion.runtime-estimate.v1.json",
        ),
        ("run-profile", "schemas/tekmerion.run-profile.v1.json"),
        ("config", "schemas/tekmerion.config.v1.json"),
        (
            "coverage-dashboard",
            "schemas/tekmerion.coverage-dashboard.v1.json",
        ),
        ("doctor", "schemas/tekmerion.doctor.v1.json"),
    ];
    let mut present_schemas = Vec::new();
    let mut missing_schemas = Vec::new();
    for (_name, relative) in schema_files {
        let path = repo_root.join(relative);
        let ok = fs::read(&path)
            .ok()
            .and_then(|bytes| json::parse(&bytes).ok())
            .is_some();
        if ok {
            present_schemas.push(Json::Str(relative.to_string()));
        } else {
            missing_schemas.push(relative.to_string());
        }
    }
    let sample_event = ExecutionEvent {
        schema_version: EXECUTION_EVENT_SCHEMA_VERSION,
        event: "run.started".to_string(),
        run_id: "run-doctor".to_string(),
        correlation_id: "corr-doctor".to_string(),
        sequence: 0,
        phase: "load_semantics".to_string(),
        obligation_id: None,
        target: Some("doctor-selftest".to_string()),
        elapsed_ms: 0.0,
        progress: Progress::unavailable("doctor selftest"),
        eta: Eta::unavailable("doctor selftest"),
        resources: Resources::sample(),
        metrics: BTreeMap::new(),
        error: None,
        detail: None,
    };
    let schema_path = repo_root.join("schemas/tekmerion.execution-event.v1.json");
    let event_validation = schema_validate::validate_file(&schema_path, &sample_event.to_json());
    let present_count = present_schemas.len();
    let mut schema_data = BTreeMap::new();
    schema_data.insert("present".into(), Json::Arr(present_schemas));
    schema_data.insert(
        "missing".into(),
        Json::Arr(missing_schemas.iter().cloned().map(Json::Str).collect()),
    );
    schema_data.insert(
        "execution_event_schema_id".into(),
        Json::Str(EXECUTION_EVENT_SCHEMA.to_string()),
    );
    schema_data.insert(
        "sample_event_valid".into(),
        Json::Bool(event_validation.is_ok()),
    );
    if let Err(errors) = &event_validation {
        schema_data.insert(
            "sample_event_errors".into(),
            Json::Arr(errors.iter().cloned().map(Json::Str).collect()),
        );
    }
    let schema_status = if !missing_schemas.is_empty() || event_validation.is_err() {
        "fail"
    } else {
        "ok"
    };
    checks.push(Check {
        name: "schemas",
        status: schema_status,
        detail: if schema_status == "ok" {
            format!(
                "{} observability schema(s) present; execution-event schema validates a live sample event",
                present_count
            )
        } else {
            format!(
                "missing schema(s): {}; execution-event sample valid={}",
                if missing_schemas.is_empty() {
                    "none".to_string()
                } else {
                    missing_schemas.join(", ")
                },
                event_validation.is_ok()
            )
        },
        data: Some(Json::Obj(schema_data)),
    });

    // 10. Project-local config validity.
    match crate::tools::cli_config::load_config(repo_root, None) {
        Ok(config) => checks.push(Check {
            name: "config",
            status: "ok",
            detail: match &config.path {
                Some(path) => format!(
                    "{} parsed; profiles={}",
                    path.display(),
                    if config.profiles.is_empty() {
                        "none".to_string()
                    } else {
                        config
                            .profiles
                            .keys()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                ),
                None => format!(
                    "no project-local config ({} absent); defaults in use",
                    crate::tools::cli_config::CONFIG_PATH
                ),
            },
            data: Some(config.to_json()),
        }),
        Err(error) => checks.push(Check {
            name: "config",
            status: "fail",
            detail: error,
            data: None,
        }),
    }

    // 11. State directory writability.
    let state_ok = fs::create_dir_all(state_dir).is_ok() && {
        let probe = state_dir.join(format!(
            ".doctor-probe-{}-{}",
            std::process::id(),
            proc::now_unix_ms()
        ));
        match fs::write(&probe, b"probe") {
            Ok(()) => {
                let _ = fs::remove_file(&probe);
                true
            }
            Err(_) => false,
        }
    };
    checks.push(Check {
        name: "state_dir",
        status: if state_ok { "ok" } else { "fail" },
        detail: format!("{} writable={}", state_dir.display(), state_ok),
        data: None,
    });

    // 12. Host memory diagnostic (policy note only; does not fail the doctor).
    let system = proc::system_memory();
    let mut memory = BTreeMap::new();
    memory.insert(
        "total_bytes".into(),
        system
            .total_bytes
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    memory.insert(
        "available_bytes".into(),
        system
            .available_bytes
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    let policy_ok = system
        .available_bytes
        .map(|available| available >= 48 * 1024 * 1024 * 1024)
        .unwrap_or(false);
    if let Some(available) = system.available_bytes {
        memory.insert("available_gb".into(), Json::Num(format_bytes_gb(available)));
    }
    memory.insert("three_times_16g_policy_ok".into(), Json::Bool(policy_ok));
    memory.insert(
        "note".into(),
        Json::Str(
            "AGENTS.md §7a: a 16G per-process RLIMIT_AS run requires >=48G available (3x). \
             The CLI budget mechanism is cooperative VmRSS monitoring and does not install RLIMIT_AS."
                .to_string(),
        ),
    );
    checks.push(Check {
        name: "memory",
        status: if policy_ok { "ok" } else { "warn" },
        detail: match system.available_bytes {
            Some(available) => format!(
                "available {:.1} GiB of {} (3x-16G policy gate ok={})",
                format_bytes_gb(available),
                system
                    .total_bytes
                    .map(|n| format!("{:.1} GiB", format_bytes_gb(n)))
                    .unwrap_or_else(|| "unknown".to_string()),
                policy_ok
            ),
            None => "memory information unavailable (/proc/meminfo unreadable)".to_string(),
        },
        data: Some(Json::Obj(memory)),
    });

    // 13. Environment diagnostics.
    let env = crate::tools::cli_config::env_diagnostics();
    let mut env_set = Vec::new();
    if let Some(obj) = env.as_obj() {
        for (key, value) in obj {
            if !matches!(value, Json::Null) {
                env_set.push(Json::Str(key.clone()));
            }
        }
    }
    checks.push(Check {
        name: "env",
        status: "ok",
        detail: format!(
            "recognized environment variables set: {}",
            if env_set.is_empty() {
                "none".to_string()
            } else {
                json::encode(&Json::Arr(env_set))
            }
        ),
        data: Some(env),
    });

    // 14. Claim-kind support summary (native vs porting blockers).
    let mut kinds = BTreeMap::new();
    kinds.insert(
        "native_full".into(),
        Json::Arr(
            NATIVE_FULL_KINDS
                .iter()
                .map(|s| Json::Str((*s).to_string()))
                .collect(),
        ),
    );
    kinds.insert(
        "native_partial".into(),
        Json::Arr(
            NATIVE_PARTIAL_KINDS
                .iter()
                .map(|s| Json::Str((*s).to_string()))
                .collect(),
        ),
    );
    kinds.insert(
        "porting_blocked".into(),
        Json::Arr(
            PORTING_BLOCKED_KINDS
                .iter()
                .map(|s| Json::Str((*s).to_string()))
                .collect(),
        ),
    );
    checks.push(Check {
        name: "claim_kinds",
        status: "ok",
        detail: format!(
            "claim kinds: {} native full, {} partial (explicit blockers), {} porting-blocked; no Python invoked",
            NATIVE_FULL_KINDS.len(),
            NATIVE_PARTIAL_KINDS.len(),
            PORTING_BLOCKED_KINDS.len()
        ),
        data: Some(Json::Obj(kinds)),
    });

    let ok_count = checks.iter().filter(|c| c.status == "ok").count();
    let warn_count = checks.iter().filter(|c| c.status == "warn").count();
    let fail_count = checks.iter().filter(|c| c.status == "fail").count();
    let exit_code = if fail_count > 0 {
        2
    } else if warn_count > 0 {
        1
    } else {
        0
    };

    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str(DOCTOR_SCHEMA.to_string()));
    map.insert("tool".into(), Json::Str("tekmerion".to_string()));
    map.insert("tool_version".into(), Json::Str(TOOL_VERSION.to_string()));
    map.insert(
        "generated_unix_ms".into(),
        Json::Num(proc::now_unix_ms() as f64),
    );
    map.insert(
        "repo_root".into(),
        Json::Str(repo_root.to_string_lossy().into_owned()),
    );
    map.insert(
        "state_dir".into(),
        Json::Str(state_dir.to_string_lossy().into_owned()),
    );
    let mut summary = BTreeMap::new();
    summary.insert("ok".into(), Json::Num(ok_count as f64));
    summary.insert("warn".into(), Json::Num(warn_count as f64));
    summary.insert("fail".into(), Json::Num(fail_count as f64));
    summary.insert("exit_code".into(), Json::Num(exit_code as f64));
    map.insert("summary".into(), Json::Obj(summary));
    map.insert(
        "checks".into(),
        Json::Arr(checks.iter().map(Check::to_json).collect()),
    );
    map.insert("python_invoked".into(), Json::Bool(false));
    Json::Obj(map)
}

fn json_num_u64(value: &Json) -> Option<u64> {
    match value {
        Json::Num(n) => Some(*n as u64),
        _ => None,
    }
}

pub fn doctor_exit_code(doc: &Json) -> i32 {
    doc.get("summary")
        .and_then(|summary| summary.get("exit_code"))
        .and_then(json_num_u64)
        .unwrap_or(2) as i32
}

pub fn render_doctor_human(doc: &Json) -> String {
    let mut out = String::new();
    if let Some(summary) = doc.get("summary") {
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
    if let Some(Json::Arr(checks)) = doc.get("checks") {
        for check in checks {
            out.push_str(&format!(
                "[{}] {}: {}\n",
                check.get("status").and_then(Json::as_str).unwrap_or("?"),
                check.get("name").and_then(Json::as_str).unwrap_or("?"),
                check.get("detail").and_then(Json::as_str).unwrap_or("")
            ));
        }
    }
    out
}

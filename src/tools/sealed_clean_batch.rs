//! Native port of `tools/sealed_clean_batch.py` (T11.131.6g).
//!
//! Bounded parallel batch driver for the sealed-clean fork server.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::tools::attempt_ledger::{self, FinalizeArgs, RecordArgs};
use crate::tools::gov_util;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sealed_capture_binding;
use crate::tools::sealed_clean_capture::{self as scc, Rec, StartServerOptions};
use crate::tools::sha256;
use crate::tools::worker_cgroup;

pub const BATCH_PROTOCOL: &str = "tekmerion-sealed-clean-batch/v1";
pub const JOB_KEYS: [&str; 8] = [
    "id",
    "arch",
    "plugin",
    "plugin_sha256",
    "out",
    "isolation",
    "workdir",
    "cleanup",
];
pub const OPTIONAL_JOB_KEYS: [&str; 1] = ["memory_mb"];
pub const CAPTURE_JOB_OPTION_KEYS: [(&str, &str); 12] = [
    ("statement", "--statement"),
    ("statement_from_problems", "--statement-from-problems"),
    ("object", "--object"),
    ("answer", "--answer"),
    ("library_dir", "--library-dir"),
    ("exec_ctor", "--exec-ctor"),
    ("mc_name", "--mc-name"),
    ("exec_name", "--exec-name"),
    ("expected_statements", "--expected-statements"),
    ("artifact_bindings", "--artifact-bindings"),
    ("sealed_manifest", "--sealed-manifest"),
    ("adjudicator", "--adjudicator"),
];

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

pub fn safe_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

pub fn fresh_dir(path: &Path, mode: u32) -> Result<(), String> {
    if path.exists() {
        fs::remove_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))?;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub fn deterministic_isolation(text: &str) -> J {
    let exclude = [
        "isolation_pid",
        "isolation_ppid",
        "isolation_pgid",
        "isolation_sid",
        "isolation_cwd",
        "isolation_job_id",
        "isolation_batch_index",
        "isolation_cgroup",
    ];
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            if !exclude.contains(&key) {
                out.insert(key.to_string(), value.to_string());
            }
        }
    }
    J::obj(
        out.into_iter()
            .map(|(k, v)| (k, J::str(v)))
            .collect::<Vec<_>>(),
    )
}

pub fn normalize_transcript_for_digest(text: &str) -> String {
    let mut kept = Vec::new();
    for line in text.lines() {
        if line.starts_with("CPU time (user):") {
            continue;
        }
        kept.push(line);
    }
    let mut out = kept.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn response_str(response: &J, key: &str) -> String {
    response
        .get(key)
        .map(|v| match v {
            J::Null => String::new(),
            other => other.py_str(),
        })
        .unwrap_or_default()
}

pub fn deterministic_job_record(
    index: usize,
    job_id: &str,
    kind: &str,
    response: &J,
    transcript_text: &str,
    isolation_text: &str,
    plugin_sha: &str,
    extra: Option<J>,
) -> J {
    let normalized = normalize_transcript_for_digest(transcript_text);
    let mut members: Vec<(String, J)> = vec![
        ("index".to_string(), J::int(index as i64)),
        ("id".to_string(), J::str(job_id.to_string())),
        ("kind".to_string(), J::str(kind.to_string())),
        (
            "server_kind".to_string(),
            J::str(response_str(response, "_kind")),
        ),
        ("rc".to_string(), J::str(response_str(response, "rc"))),
        (
            "parent_unchanged".to_string(),
            J::str(response_str(response, "parent_unchanged")),
        ),
        (
            "scratch_purged".to_string(),
            J::str(response_str(response, "scratch_purged")),
        ),
        (
            "transcript_sha256".to_string(),
            J::str(sha256_bytes(normalized.as_bytes())),
        ),
        (
            "isolation_static".to_string(),
            deterministic_isolation(isolation_text),
        ),
        ("plugin_sha256".to_string(), J::str(plugin_sha.to_string())),
    ];
    if response.get("_kind").and_then(J::as_str) == Some("REFUSED") {
        members.push((
            "refusal_reason".to_string(),
            J::str(response_str(response, "reason")),
        ));
    }
    if let Some(extra) = extra {
        if let J::Obj(extra_members) = extra {
            for (key, value) in extra_members {
                if let Some(existing) = members.iter_mut().find(|(k, _)| *k == key) {
                    existing.1 = value;
                } else {
                    members.push((key, value));
                }
            }
        }
    }
    J::obj(members)
}

pub fn deterministic_results_digest(records: &[J]) -> String {
    sha256_bytes(canonical_json(&J::Arr(records.to_vec())).as_bytes())
}

fn sorted_keys_repr(keys: &BTreeSet<String>) -> String {
    format!(
        "[{}]",
        keys.iter()
            .map(|k| gov_util::py_repr(k))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

pub type Descriptor = BTreeMap<String, String>;

fn path_conflict(a: &str, b: &str) -> bool {
    let ra = gov_util::realpath_string(Path::new(a));
    let rb = gov_util::realpath_string(Path::new(b));
    if a == b || ra == rb {
        return true;
    }
    for (left, right) in [(a, b), (ra.as_str(), rb.as_str())] {
        let left_dir = if left.ends_with('/') {
            left.to_string()
        } else {
            format!("{left}/")
        };
        let right_dir = if right.ends_with('/') {
            right.to_string()
        } else {
            format!("{right}/")
        };
        if right.starts_with(&left_dir) || left.starts_with(&right_dir) {
            return true;
        }
    }
    false
}

pub fn validate_descriptors(descriptors: &[Descriptor]) -> Result<(), String> {
    if descriptors.is_empty() {
        return Err("empty-batch".to_string());
    }
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut paths: Vec<(usize, String)> = Vec::new();
    for (idx, desc) in descriptors.iter().enumerate() {
        let keys: BTreeSet<String> = desc.keys().cloned().collect();
        let expected: BTreeSet<String> = JOB_KEYS.iter().map(|k| k.to_string()).collect();
        let allowed: BTreeSet<String> = JOB_KEYS
            .iter()
            .chain(OPTIONAL_JOB_KEYS.iter())
            .map(|k| k.to_string())
            .collect();
        let missing: BTreeSet<String> = expected.difference(&keys).cloned().collect();
        let extra: BTreeSet<String> = keys.difference(&allowed).cloned().collect();
        if !missing.is_empty() || !extra.is_empty() {
            let diff: BTreeSet<String> = missing.into_iter().chain(extra).collect();
            return Err(format!("job-{idx}:bad-keys:{}", sorted_keys_repr(&diff)));
        }
        if let Some(raw) = desc.get("memory_mb") {
            match raw.trim().parse::<i64>() {
                Ok(value) if value > 0 => {}
                _ => return Err(format!("job-{idx}:bad-memory-mb:{raw}")),
            }
        }
        let job_id = desc.get("id").cloned().unwrap_or_default();
        if !safe_id(&job_id) {
            return Err(format!("job-{idx}:bad-id:{}", gov_util::py_repr(&job_id)));
        }
        if !seen_ids.insert(job_id.clone()) {
            return Err(format!("batch-duplicate-id:{job_id}"));
        }
        for key in ["plugin", "out", "isolation", "workdir"] {
            let value = desc.get(key).cloned().unwrap_or_default();
            if !value.starts_with('/') || value.contains("/../") || value.ends_with("/..") {
                return Err(format!("job-{idx}:bad-{key}-path:{value}"));
            }
            if key != "plugin" {
                paths.push((idx, value));
            }
        }
        let cleanup = desc.get("cleanup").cloned().unwrap_or_default();
        if cleanup != "0" && cleanup != "1" {
            return Err(format!("job-{idx}:bad-cleanup"));
        }
    }
    for i in 0..paths.len() {
        for j in (i + 1)..paths.len() {
            let (idx_a, pa) = &paths[i];
            let (idx_b, pb) = &paths[j];
            if idx_a != idx_b && path_conflict(pa, pb) {
                return Err("batch-path-overlap".to_string());
            }
        }
    }
    for (idx, desc) in descriptors.iter().enumerate() {
        for key in ["plugin", "out", "isolation", "workdir"] {
            let value = desc.get(key).cloned().unwrap_or_default();
            if value.starts_with('/') && value.contains("/./") {
                return Err(format!("job-{idx}:bad-{key}-path"));
            }
        }
    }
    Ok(())
}

pub fn prepare_prebuilt_job(
    job: &J,
    spec: &J,
    batch_dir: &Path,
    index: usize,
) -> Result<(Descriptor, J), String> {
    let job_id = job
        .get("id")
        .map(|v| {
            if v.is_null() {
                String::new()
            } else {
                v.py_str()
            }
        })
        .unwrap_or_default();
    if !safe_id(&job_id) {
        return Err(format!(
            "sealed_clean_batch: job-{index}: bad id {}",
            gov_util::py_repr(&job_id)
        ));
    }
    let job_dir = batch_dir.join("jobs").join(&job_id);
    fresh_dir(&job_dir, 0o700)?;
    let raw_plugin = job.get("plugin").map(J::py_str).unwrap_or_default();
    let plugin = if !raw_plugin.is_empty() && Path::new(&raw_plugin).is_absolute() {
        scc::resolve_path(Path::new(&raw_plugin))
    } else {
        scc::resolve_path(&scc::repo_root().join(&raw_plugin))
    };
    if !plugin.is_file() {
        return Err(format!(
            "sealed_clean_batch: job-{index}: plugin not found: {}",
            plugin.display()
        ));
    }
    let mut plugin_sha = job
        .get("plugin_sha256")
        .map(J::py_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let got_sha = sha256_file(&plugin)?;
    if plugin_sha.is_empty() {
        plugin_sha = got_sha.clone();
    }
    if plugin_sha != got_sha {
        return Err(format!(
            "sealed_clean_batch: job-{index}: plugin sha256 mismatch"
        ));
    }
    let arch = job
        .get("arch")
        .map(J::py_str)
        .or_else(|| spec.get("arch").map(J::py_str))
        .unwrap_or_else(|| "arm".to_string());
    let child_work = job_dir.join("child_work");
    fresh_dir(&child_work, 0o700)?;
    let mut transcript = job_dir.join("verdict.transcript");
    let mut isolation = job_dir.join("isolation.txt");
    if let Some(value) = job.get("transcript") {
        transcript = scc::resolve_path(Path::new(&value.py_str()));
        let _ = fs::create_dir_all(transcript.parent().unwrap_or(Path::new(".")));
    }
    if let Some(value) = job.get("isolation") {
        isolation = scc::resolve_path(Path::new(&value.py_str()));
        let _ = fs::create_dir_all(isolation.parent().unwrap_or(Path::new(".")));
    }
    let mut child_work_final = child_work.clone();
    if let Some(value) = job.get("workdir") {
        child_work_final = scc::resolve_path(Path::new(&value.py_str()));
        fresh_dir(&child_work_final, 0o700)?;
    }
    let mut desc = Descriptor::new();
    desc.insert("id".to_string(), job_id.clone());
    desc.insert("arch".to_string(), arch.clone());
    desc.insert("plugin".to_string(), plugin.to_string_lossy().to_string());
    desc.insert("plugin_sha256".to_string(), plugin_sha.clone());
    desc.insert("out".to_string(), transcript.to_string_lossy().to_string());
    desc.insert(
        "isolation".to_string(),
        isolation.to_string_lossy().to_string(),
    );
    desc.insert(
        "workdir".to_string(),
        child_work_final.to_string_lossy().to_string(),
    );
    desc.insert("cleanup".to_string(), "1".to_string());
    if let Some(value) = job.get("memory_mb") {
        desc.insert("memory_mb".to_string(), value.py_str());
    }
    let info = J::obj([
        ("kind", J::str("plugin")),
        ("job_dir", J::str(job_dir.to_string_lossy().to_string())),
        (
            "transcript",
            J::str(transcript.to_string_lossy().to_string()),
        ),
        ("isolation", J::str(isolation.to_string_lossy().to_string())),
        ("plugin_sha", J::str(plugin_sha)),
        ("arch", J::str(arch)),
    ]);
    Ok((desc, info))
}

pub fn prepare_obligation_job(
    job: &J,
    spec: &J,
    batch_dir: &Path,
    index: usize,
    cap: &str,
    timeout: i64,
    image_dir: &Path,
) -> Result<(Descriptor, J), String> {
    let task = job.get("task").map(J::py_str).unwrap_or_default();
    if task.is_empty() || job.get("id").is_none() {
        return Err(format!(
            "sealed_clean_batch: job-{index}: obligation needs id and task"
        ));
    }
    let job_id = job.get("id").map(J::py_str).unwrap_or_default();
    if !safe_id(&job_id) {
        return Err(format!(
            "sealed_clean_batch: job-{index}: bad id {}",
            gov_util::py_repr(&job_id)
        ));
    }
    let job_dir = batch_dir.join("jobs").join(&job_id);
    fresh_dir(&job_dir, 0o700)?;
    let plan_path = job_dir.join("plan.json");
    let arch = job
        .get("arch")
        .map(J::py_str)
        .or_else(|| spec.get("arch").map(J::py_str))
        .unwrap_or_else(|| "arm".to_string());
    let capture_bin = scc::sibling_tool("sealed_clean_capture")?;
    let mut cmd = Command::new(&capture_bin);
    cmd.arg("--task")
        .arg(&task)
        .arg("--arch")
        .arg(&arch)
        .arg("--image-dir")
        .arg(image_dir)
        .arg("--workdir")
        .arg(job_dir.join("capture"))
        .arg("--cap")
        .arg(cap)
        .arg("--timeout")
        .arg(timeout.to_string())
        .arg("--build-only")
        .arg("--plan-out")
        .arg(&plan_path);
    for (key, flag) in CAPTURE_JOB_OPTION_KEYS {
        if let Some(value) = job.get(key) {
            cmd.arg(flag).arg(value.py_str());
        }
    }
    let extra_modules: Vec<String> = match job.get("extra_module") {
        Some(J::Str(s)) => vec![s.clone()],
        Some(J::Arr(items)) => items.iter().map(J::py_str).collect(),
        _ => Vec::new(),
    };
    for module in extra_modules {
        cmd.arg("--extra-module").arg(module);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("sealed_clean_batch: job-{index} ({job_id}) build failed: {e}"))?;
    if !output.status.success() {
        let rc = output.status.code().unwrap_or(1);
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let tail: String = combined
            .chars()
            .rev()
            .take(2000)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        return Err(format!(
            "sealed_clean_batch: job-{index} ({job_id}) build failed rc={rc}: {tail}"
        ));
    }
    let plan_text = fs::read_to_string(&plan_path).map_err(|e| format!("{e}"))?;
    let mut plan =
        py_json::parse(&plan_text, ParseOptions::relaxed()).map_err(|e| format!("{e:?}"))?;
    let theorem = plan
        .get("theorem")
        .and_then(J::as_str)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| task.rsplit('.').next().unwrap_or(&task).to_string());
    plan.insert("theorem", J::str(theorem));
    let _ = fs::write(
        &plan_path,
        format!("{}\n", plan.dumps_pretty(2, true, true)),
    );
    let get = |key: &str| -> String { plan.get(key).map(J::py_str).unwrap_or_default() };
    let arch_v = get("arch");
    let plugin_v = get("plugin");
    let plugin_sha_v = get("plugin_sha");
    let transcript_v = get("transcript");
    let isolation_v = get("isolation");
    let workdir_v = get("child_work");
    let mut desc = Descriptor::new();
    desc.insert("id".to_string(), job_id.clone());
    desc.insert("arch".to_string(), arch_v.clone());
    desc.insert("plugin".to_string(), plugin_v);
    desc.insert("plugin_sha256".to_string(), plugin_sha_v.clone());
    desc.insert("out".to_string(), transcript_v.clone());
    desc.insert("isolation".to_string(), isolation_v.clone());
    desc.insert("workdir".to_string(), workdir_v);
    desc.insert("cleanup".to_string(), "1".to_string());
    if let Some(value) = job.get("memory_mb") {
        desc.insert("memory_mb".to_string(), value.py_str());
    }
    let info = J::obj([
        ("kind", J::str("obligation")),
        ("job_dir", J::str(job_dir.to_string_lossy().to_string())),
        ("plan", plan),
        ("transcript", J::str(transcript_v)),
        ("isolation", J::str(isolation_v)),
        ("plugin_sha", J::str(plugin_sha_v)),
        ("arch", J::str(arch_v)),
    ]);
    Ok((desc, info))
}

pub fn adjudicate_obligation(info: &J, response: &J) -> (bool, J) {
    let plan = info.get("plan").cloned().unwrap_or(J::Null);
    let transcript = info.get("transcript").and_then(J::as_str).unwrap_or("");
    let kernel_rc = if response.get("_kind").and_then(J::as_str) == Some("RESULT") {
        response
            .get("rc")
            .and_then(J::as_str)
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(255)
    } else {
        1
    };
    let mut expected = plan
        .get("expected")
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
    let derive_inline = plan.get("derive_inline").and_then(J::as_i64) == Some(1);
    if derive_inline {
        match sealed_capture_binding::extract(transcript) {
            Ok(digest) => expected = digest,
            Err(_) => {
                return (
                    false,
                    J::obj([
                        ("adjudicator_rc", J::int(-4)),
                        ("expected", J::str(expected)),
                        ("error", J::str("no-derivable-expected")),
                    ]),
                );
            }
        }
    }
    let adj = plan.get("adjudicator").and_then(J::as_str).unwrap_or("");
    let theorem = plan.get("theorem").and_then(J::as_str).unwrap_or("");
    let expected_object = plan
        .get("expected_object")
        .and_then(J::as_str)
        .unwrap_or("");
    let answer_fed = plan.get("answer_fed").and_then(J::as_str).unwrap_or("");
    let answer_fed_sha = plan.get("answer_fed_sha").and_then(J::as_str).unwrap_or("");
    let task = plan.get("task").and_then(J::as_str).unwrap_or("");
    let output = Command::new(adj)
        .args([
            "--theorem",
            theorem,
            "--conclusion-sha256",
            &expected,
            "--object-sha256",
            expected_object,
            "--answer",
            answer_fed,
            "--answer-digest",
            answer_fed_sha,
            "--transcript",
            transcript,
            "--exit-code",
            &kernel_rc.to_string(),
            "--source",
            task,
        ])
        .output();
    let (rc, out, err) = match output {
        Ok(o) => (
            o.status.code().unwrap_or(1) as i64,
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        ),
        Err(error) => (-1, String::new(), format!("{error}")),
    };
    let ok =
        rc == 0 && response.get("_kind").and_then(J::as_str) == Some("RESULT") && kernel_rc == 0;
    (
        ok,
        J::obj([
            ("adjudicator_rc", J::int(rc)),
            ("expected", J::str(expected)),
            (
                "adjudicator_stdout_sha256",
                J::str(sha256_bytes(out.as_bytes())),
            ),
            (
                "adjudicator_stderr_sha256",
                J::str(sha256_bytes(err.as_bytes())),
            ),
        ]),
    )
}

pub fn server_ready_fields(log_path: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(text) = fs::read_to_string(log_path) else {
        return out;
    };
    for line in text.lines() {
        if line.contains("SEALED_CLEAN_SERVER_READY") {
            for token in line.split(' ') {
                if let Some((k, v)) = token.split_once('=') {
                    out.insert(k.to_string(), v.to_string());
                }
            }
            return out;
        }
    }
    out
}

struct Args {
    spec: String,
    image_dir: String,
    server_bin: String,
    server_socket: String,
    server_log: String,
    workdir: String,
    batch_id: String,
    workers: i64,
    memory_budget_gb: i64,
    per_worker_memory_gb: i64,
    heavy_cap_gb: i64,
    available_cores: i64,
    cap: String,
    timeout: i64,
    plan_only: bool,
    available_gb: i64,
    keep_workdir: bool,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        spec: String::new(),
        image_dir: String::new(),
        server_bin: String::new(),
        server_socket: String::new(),
        server_log: String::new(),
        workdir: String::new(),
        batch_id: String::new(),
        workers: 0,
        memory_budget_gb: 16,
        per_worker_memory_gb: scc::DEFAULT_PER_WORKER_MEMORY_GB,
        heavy_cap_gb: 16,
        available_cores: 0,
        cap: scc::CAP_DEFAULT.to_string(),
        timeout: 300,
        plan_only: false,
        available_gb: 0,
        keep_workdir: false,
    };
    let mut i = 0usize;
    while i < argv.len() {
        let key = argv[i].as_str();
        let mut take = || -> Result<String, String> {
            if i + 1 >= argv.len() {
                return Err(format!("argument {key}: expected one argument"));
            }
            let value = argv[i + 1].clone();
            i += 2;
            Ok(value)
        };
        match key {
            "--spec" => args.spec = take()?,
            "--image-dir" => args.image_dir = take()?,
            "--server-bin" => args.server_bin = take()?,
            "--server-socket" => args.server_socket = take()?,
            "--server-log" => args.server_log = take()?,
            "--workdir" => args.workdir = take()?,
            "--batch-id" => args.batch_id = take()?,
            "--workers" => args.workers = take()?.parse().map_err(|_| "invalid int".to_string())?,
            "--memory-budget-gb" => {
                args.memory_budget_gb = take()?.parse().map_err(|_| "invalid int".to_string())?
            }
            "--per-worker-memory-gb" => {
                args.per_worker_memory_gb =
                    take()?.parse().map_err(|_| "invalid int".to_string())?
            }
            "--heavy-cap-gb" => {
                args.heavy_cap_gb = take()?.parse().map_err(|_| "invalid int".to_string())?
            }
            "--available-cores" => {
                args.available_cores = take()?.parse().map_err(|_| "invalid int".to_string())?
            }
            "--cap" => args.cap = take()?,
            "--timeout" => args.timeout = take()?.parse().map_err(|_| "invalid int".to_string())?,
            "--plan-only" => {
                args.plan_only = true;
                i += 1;
            }
            "--available-gb" => {
                args.available_gb = take()?.parse().map_err(|_| "invalid int".to_string())?
            }
            "--keep-workdir" => {
                args.keep_workdir = true;
                i += 1;
            }
            "-h" | "--help" => return Err("help".to_string()),
            other => return Err(format!("unrecognized arguments: {other}")),
        }
    }
    for (flag, value) in [
        ("--spec", &args.spec),
        ("--image-dir", &args.image_dir),
        ("--workdir", &args.workdir),
    ] {
        if value.is_empty() {
            return Err(format!("the following arguments are required: {flag}"));
        }
    }
    Ok(args)
}

fn rec_from_j(value: &J) -> Rec {
    let mut rec = Rec::default();
    if let J::Obj(members) = value {
        for (k, v) in members {
            rec.fields.push((
                k.clone(),
                if v.is_null() {
                    String::new()
                } else {
                    v.py_str()
                },
            ));
        }
    }
    rec
}

pub fn run_cli(argv: &[String]) -> i32 {
    let args = match parse_args(argv) {
        Ok(args) => args,
        Err(message) => {
            if message == "help" {
                println!("usage: sealed_clean_batch --spec FILE --image-dir DIR --workdir DIR ...");
                return 0;
            }
            eprintln!("sealed_clean_batch: error: {message}");
            return 2;
        }
    };
    let image_dir = scc::resolve_path(Path::new(&args.image_dir));
    let manifest_path = image_dir.join("manifest.json");
    if !manifest_path.is_file() {
        eprintln!("sealed_clean_batch: refused: image manifest missing");
        return 3;
    }
    let image_manifest = match fs::read_to_string(&manifest_path)
        .ok()
        .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).ok())
    {
        Some(doc) => doc,
        None => {
            eprintln!("sealed_clean_batch: refused: image manifest unreadable");
            return 3;
        }
    };
    let spec = match fs::read_to_string(&args.spec)
        .ok()
        .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).ok())
    {
        Some(doc) => doc,
        None => {
            eprintln!("sealed_clean_batch: refused: spec unreadable");
            return 2;
        }
    };
    let jobs_spec: Vec<J> = match spec.get("jobs").and_then(J::as_arr) {
        Some(items) if !items.is_empty() => items.to_vec(),
        _ => {
            eprintln!("sealed_clean_batch: refused: spec has no jobs");
            return 2;
        }
    };
    let batch_id = if !args.batch_id.is_empty() {
        args.batch_id.clone()
    } else {
        spec.get("batch_id").map(J::py_str).unwrap_or_default()
    };
    if !safe_id(&batch_id) {
        eprintln!(
            "sealed_clean_batch: refused: bad batch_id {}",
            gov_util::py_repr(&batch_id)
        );
        return 2;
    }
    let ids: Vec<String> = jobs_spec
        .iter()
        .map(|job| job.get("id").map(J::py_str).unwrap_or_default())
        .collect();
    let unique: BTreeSet<String> = ids.iter().cloned().collect();
    if unique.len() != ids.len() || ids.iter().any(|i| !safe_id(i)) {
        eprintln!("sealed_clean_batch: refused: bad or duplicate job ids");
        return 2;
    }
    let available_gb = if args.plan_only && args.available_gb > 0 {
        args.available_gb
    } else {
        match scc::available_memory_gb() {
            Ok(v) => v,
            Err(message) => {
                eprintln!("sealed_clean_batch: refused: {message}");
                return 3;
            }
        }
    };
    let cores = if args.available_cores > 0 {
        args.available_cores
    } else {
        scc::available_cores()
    };
    let worker_plan = match scc::compute_worker_plan_with_cores(
        available_gb,
        cores,
        args.workers,
        args.memory_budget_gb,
        args.per_worker_memory_gb,
        args.heavy_cap_gb,
        64,
    ) {
        Ok(plan) => plan,
        Err(message) => {
            eprintln!("sealed_clean_batch: refused: {message}");
            return 3;
        }
    };
    if args.plan_only {
        let summary = J::obj([
            ("protocol", J::str("tekmerion-sealed-clean-batch-plan/v1")),
            ("batch_id", J::str(batch_id)),
            ("job_count", J::int(jobs_spec.len() as i64)),
            ("job_ids", J::Arr(ids.into_iter().map(J::str).collect())),
            ("worker_plan", worker_plan),
            (
                "image_freeze_digest",
                image_manifest
                    .get("freeze_digest")
                    .cloned()
                    .unwrap_or(J::Null),
            ),
        ]);
        println!("{}", summary.dumps_pretty(2, true, true));
        return 0;
    }

    let workdir = scc::resolve_path(Path::new(&args.workdir));
    if workdir.exists() && !args.keep_workdir {
        let _ = fs::remove_dir_all(&workdir);
    }
    if let Err(error) = fs::create_dir_all(&workdir) {
        eprintln!("sealed_clean_batch: {error}");
        return 1;
    }
    let _ = fs::create_dir_all(workdir.join("jobs"));

    let mut descriptors: Vec<Descriptor> = Vec::new();
    let mut infos: Vec<J> = Vec::new();
    for (index, job) in jobs_spec.iter().enumerate() {
        if job.as_obj().is_none() {
            eprintln!("sealed_clean_batch: job-{index} not an object");
            return 2;
        }
        println!(
            "SEALED_CLEAN_BATCH_PROGRESS phase=prepare job={}/{} id={}",
            index + 1,
            jobs_spec.len(),
            ids[index]
        );
        let prepared = if job.get("plugin").is_some() {
            prepare_prebuilt_job(job, &spec, &workdir, index)
        } else {
            prepare_obligation_job(
                job,
                &spec,
                &workdir,
                index,
                &args.cap,
                args.timeout,
                &image_dir,
            )
        };
        match prepared {
            Ok((desc, info)) => {
                descriptors.push(desc);
                infos.push(info);
            }
            Err(message) => {
                eprintln!("{message}");
                return if message.contains("build failed") {
                    1
                } else {
                    2
                };
            }
        }
    }
    if let Err(error) = validate_descriptors(&descriptors) {
        eprintln!("sealed_clean_batch: refused: {error}");
        return 2;
    }

    let server_bin = if !args.server_bin.is_empty() {
        scc::resolve_path(Path::new(&args.server_bin))
    } else {
        scc::resolve_path(
            &image_dir
                .parent()
                .unwrap_or(Path::new("/"))
                .join("bin/sealed_clean_server.exe"),
        )
    };
    let mut proc: Option<scc::ServerProc> = None;
    let socket_path: PathBuf;
    let server_log: Option<PathBuf>;
    let mut ready_wall: Option<f64> = None;
    let server_config: (i64, i64, i64);
    if !args.server_socket.is_empty() {
        socket_path = scc::resolve_path(Path::new(&args.server_socket));
        if !socket_path.exists() {
            eprintln!(
                "sealed_clean_batch: refused: server socket missing {}",
                socket_path.display()
            );
            return 3;
        }
        let ready = if !args.server_log.is_empty() {
            server_ready_fields(Path::new(&args.server_log))
        } else {
            BTreeMap::new()
        };
        server_log = if args.server_log.is_empty() {
            None
        } else {
            Some(PathBuf::from(&args.server_log))
        };
        let default_get =
            |key: &str| -> i64 { worker_plan.get(key).and_then(J::as_i64).unwrap_or(0) };
        server_config = (
            ready
                .get("max_workers")
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| default_get("max_workers")),
            ready
                .get("memory_budget_mb")
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| default_get("memory_budget_mb")),
            ready
                .get("per_worker_memory_mb")
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| default_get("per_worker_memory_mb")),
        );
    } else {
        if !server_bin.is_file() {
            eprintln!(
                "sealed_clean_batch: refused: server missing {}",
                server_bin.display()
            );
            return 3;
        }
        if let Err(reason) = worker_cgroup::probe_delegated_parent() {
            eprintln!("sealed_clean_batch: refused: {reason}");
            return 3;
        }
        socket_path = workdir.join("batch.sock");
        let log = workdir.join("server.log");
        let max_workers = worker_plan
            .get("max_workers")
            .and_then(J::as_i64)
            .unwrap_or(0);
        let memory_budget_mb = worker_plan
            .get("memory_budget_mb")
            .and_then(J::as_i64)
            .unwrap_or(0);
        let per_worker_memory_mb = worker_plan
            .get("per_worker_memory_mb")
            .and_then(J::as_i64)
            .unwrap_or(0);
        match scc::start_server(StartServerOptions {
            image_dir: &image_dir,
            server_bin: &server_bin,
            socket_path: &socket_path,
            log_path: &log,
            timeout_s: args.timeout,
            pass_fds: Vec::new(),
            env: None,
            max_workers: Some(max_workers),
            memory_budget_mb: Some(memory_budget_mb),
            per_worker_memory_mb: Some(per_worker_memory_mb),
        }) {
            Ok(p) => {
                let ready = p.ready_fields.clone();
                ready_wall = p.ready_wall;
                server_config = (
                    ready
                        .get("max_workers")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(max_workers),
                    ready
                        .get("memory_budget_mb")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(memory_budget_mb),
                    ready
                        .get("per_worker_memory_mb")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(per_worker_memory_mb),
                );
                if server_config.0 != max_workers {
                    eprintln!(
                        "sealed_clean_batch: refused: server clamped workers {} != planned {max_workers}",
                        server_config.0
                    );
                    let mut p = p;
                    p.terminate();
                    return 3;
                }
                proc = Some(p);
            }
            Err(message) => {
                eprintln!("sealed_clean_batch: refused: {message}");
                return 3;
            }
        }
        server_log = Some(log);
    }
    let _ = server_log;

    let t0 = Instant::now();
    println!(
        "SEALED_CLEAN_BATCH_PROGRESS phase=submit batch_id={batch_id} jobs={} max_workers={} memory_budget_mb={} per_worker_memory_mb={}",
        descriptors.len(),
        server_config.0,
        server_config.1,
        server_config.2
    );
    let jobs_wire: Vec<Vec<(String, String)>> = descriptors
        .iter()
        .map(|d| d.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .collect();
    let response_result =
        scc::send_batch_request(&socket_path, &batch_id, &jobs_wire, args.timeout);
    if let Some(p) = proc.as_mut() {
        p.terminate();
    }
    let batch_wall = t0.elapsed().as_secs_f64();
    let response = match response_result {
        Ok(v) => v,
        Err(message) => {
            eprintln!("sealed_clean_batch: REFUSED reason={message}");
            return 4;
        }
    };
    if response.get("_kind").and_then(J::as_str) != Some("BATCH") {
        let reason = response
            .get("reason")
            .or_else(|| response.get("raw"))
            .map(J::py_str)
            .unwrap_or_else(|| "unknown".to_string());
        eprintln!("sealed_clean_batch: REFUSED reason={reason}");
        return 4;
    }
    let results: Vec<J> = response
        .get("results")
        .and_then(J::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    if results.len() != descriptors.len() {
        eprintln!(
            "sealed_clean_batch: refused: result count {} != {}",
            results.len(),
            descriptors.len()
        );
        return 5;
    }
    for (idx, rec) in results.iter().enumerate() {
        let batch_index = rec.get("batch_index").and_then(J::as_str).unwrap_or("");
        let id = rec.get("id").and_then(J::as_str).unwrap_or("");
        if batch_index != idx.to_string() || id != descriptors[idx].get("id").unwrap().as_str() {
            eprintln!("sealed_clean_batch: refused: non-deterministic result order at index {idx}");
            return 5;
        }
    }

    let mut deterministic_records: Vec<J> = Vec::new();
    let mut full_records: Vec<J> = Vec::new();
    let mut all_ok = true;
    for (idx, (desc, info, response_row)) in descriptors
        .iter()
        .zip(infos.iter())
        .zip(results.iter())
        .enumerate()
        .map(|(idx, ((d, i), r))| (idx, (d, i, r)))
    {
        let transcript_path = info.get("transcript").and_then(J::as_str).unwrap_or("");
        let isolation_path = info.get("isolation").and_then(J::as_str).unwrap_or("");
        let transcript_text = fs::read_to_string(transcript_path).unwrap_or_default();
        let isolation_text = fs::read_to_string(isolation_path).unwrap_or_default();
        let mut extra = J::obj(Vec::<(String, J)>::new());
        let mut status_ok = response_row.get("_kind").and_then(J::as_str) == Some("RESULT")
            && response_row.get("rc").and_then(J::as_str) == Some("0");
        let mut ledger_path: Option<PathBuf> = None;
        if info.get("kind").and_then(J::as_str) == Some("obligation") {
            let (adj_ok, adj_info) = adjudicate_obligation(info, response_row);
            status_ok = status_ok && adj_ok;
            let plan = info.get("plan").cloned().unwrap_or(J::Null);
            let arch = plan
                .get("arch")
                .and_then(J::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(desc.get("arch").unwrap().as_str())
                .to_string();
            let default_ctor = plan
                .get("default_exec_ctor")
                .and_then(J::as_str)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| match arch.as_str() {
                    "arm" => "ARM_MK_EXEC_RULE".to_string(),
                    "x86" => "X86_MK_EXEC_RULE".to_string(),
                    _ => String::new(),
                });
            let ctor = plan
                .get("exec_ctor")
                .and_then(J::as_str)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| default_ctor.clone());
            let mut explicit_flag = plan
                .get("exec_ctor_explicit")
                .and_then(J::as_bool)
                .unwrap_or(false);
            let mut switch_kind = plan
                .get("exec_ctor_switch_kind")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            if switch_kind.is_empty() {
                if ctor != default_ctor {
                    switch_kind = "manual_switch".to_string();
                    explicit_flag = true;
                } else {
                    switch_kind = "default".to_string();
                }
            }
            let ledger_dir = PathBuf::from(
                plan.get("workdir")
                    .and_then(J::as_str)
                    .unwrap_or_else(|| info.get("job_dir").and_then(J::as_str).unwrap_or("")),
            );
            let _ = fs::create_dir_all(&ledger_dir);
            let lp = ledger_dir.join("attempt-ledger.json");
            let kernel_rc = if response_row.get("_kind").and_then(J::as_str) == Some("RESULT") {
                response_row
                    .get("rc")
                    .and_then(J::as_str)
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(255)
            } else {
                1
            };
            let adj_rc = adj_info.get("adjudicator_rc").and_then(J::as_i64);
            let reason_text = if status_ok {
                "adjudicated-checked".to_string()
            } else {
                let ar = adj_rc
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "None".to_string());
                format!("batch-failed-kernel-rc-{kernel_rc}-adjudicator-rc-{ar}")
            };
            let task_value = plan.get("task").map(J::py_str).unwrap_or_default();
            let theorem = plan.get("theorem").map(J::py_str).unwrap_or_default();
            let record = attempt_ledger::record_attempt(RecordArgs {
                ledger_path: &lp,
                task: &task_value,
                arch: &arch,
                default_constructor: &default_ctor,
                constructor: &ctor,
                kernel_rc,
                transcript_path,
                switch_kind: Some(&switch_kind),
                explicit_constructor: explicit_flag,
                adjudicator_rc: adj_rc,
                reason: None,
                status: None,
                hand_choice: None,
                attempt_budget: None,
            });
            let finalize = record.and_then(|_| {
                attempt_ledger::finalize_attempt(FinalizeArgs {
                    ledger_path: &lp,
                    attempt_index: None,
                    outcome: if status_ok { "checked" } else { "refused" },
                    status: Some(if status_ok { "passing" } else { "failed" }),
                    reason: Some(reason_text.as_str()),
                    adjudicator_rc: adj_rc,
                    kernel_rc: None,
                })
            });
            if let Err(error) = finalize {
                eprintln!(
                    "sealed_clean_batch: refused: attempt ledger for {}: {error}",
                    desc.get("id").unwrap()
                );
                return 7;
            }
            let (_, problems) = attempt_ledger::validate_ledger_file(&lp, None, true, None, false);
            if !problems.is_empty() {
                eprintln!(
                    "sealed_clean_batch: refused: attempt ledger for {}: {}",
                    desc.get("id").unwrap(),
                    problems.first().cloned().unwrap_or_default()
                );
                return 7;
            }
            let statement_abs = plan.get("statement_abs").and_then(J::as_str).unwrap_or("");
            let object_path = plan.get("object_path").and_then(J::as_str).unwrap_or("");
            let answer_path = plan.get("answer_path").and_then(J::as_str).unwrap_or("");
            let expected_value = adj_info.get("expected").map(J::py_str).unwrap_or_default();
            let manual = switch_kind == "manual_switch";
            extra = J::obj([
                ("task", J::str(task_value)),
                ("theorem", J::str(theorem)),
                (
                    "statement_sha256",
                    J::str(sha256_file(Path::new(statement_abs)).unwrap_or_default()),
                ),
                (
                    "object_sha256",
                    J::str(sha256_file(Path::new(object_path)).unwrap_or_default()),
                ),
                (
                    "answer_sha256",
                    J::str(sha256_file(Path::new(answer_path)).unwrap_or_default()),
                ),
                ("expected_statement_sha256", J::str(expected_value)),
                (
                    "adjudicator_rc",
                    adj_info.get("adjudicator_rc").cloned().unwrap_or(J::Null),
                ),
                ("attempt_count", J::int(1)),
                ("exec_ctor_switch_kind", J::str(switch_kind.clone())),
                ("manual_switch", J::Bool(manual)),
                ("hand_choice", J::Bool(manual)),
            ]);
            ledger_path = Some(lp);
        }
        if !status_ok {
            all_ok = false;
        }
        let mut det_rec = deterministic_job_record(
            idx,
            desc.get("id").unwrap(),
            info.get("kind").and_then(J::as_str).unwrap_or(""),
            response_row,
            &transcript_text,
            &isolation_text,
            info.get("plugin_sha").and_then(J::as_str).unwrap_or(""),
            Some(extra),
        );
        det_rec.insert(
            "status",
            J::str(if status_ok { "checked" } else { "failed" }),
        );
        deterministic_records.push(det_rec.clone());
        let mut full_members: Vec<(String, J)> = match &det_rec {
            J::Obj(members) => members.clone(),
            _ => Vec::new(),
        };
        full_members.extend([
            ("response".to_string(), response_row.clone()),
            (
                "transcript".to_string(),
                J::str(transcript_path.to_string()),
            ),
            ("isolation".to_string(), J::str(isolation_path.to_string())),
            (
                "plugin".to_string(),
                J::str(desc.get("plugin").cloned().unwrap_or_default()),
            ),
            (
                "out".to_string(),
                J::str(desc.get("out").cloned().unwrap_or_default()),
            ),
            (
                "workdir".to_string(),
                J::str(desc.get("workdir").cloned().unwrap_or_default()),
            ),
        ]);
        if let Some(lp) = &ledger_path {
            if lp.is_file() {
                full_members.push((
                    "attempt_ledger".to_string(),
                    J::str(lp.to_string_lossy().to_string()),
                ));
                full_members.push((
                    "attempt_ledger_sha256".to_string(),
                    J::str(sha256_file(lp).unwrap_or_default()),
                ));
            }
        }
        full_records.push(J::obj(full_members));
        println!(
            "SEALED_CLEAN_BATCH_PROGRESS phase=result index={idx} id={} status={} rc={} child_wall_s={}",
            desc.get("id").unwrap(),
            if status_ok { "checked" } else { "failed" },
            response_row.get("rc").and_then(J::as_str).unwrap_or(""),
            response_row
                .get("child_wall_s")
                .and_then(J::as_str)
                .unwrap_or("")
        );
    }

    let digest = deterministic_results_digest(&deterministic_records);
    let manifest_base: Vec<(String, J)> = vec![
        ("protocol".to_string(), J::str(BATCH_PROTOCOL)),
        ("batch_id".to_string(), J::str(batch_id.clone())),
        (
            "image_dir".to_string(),
            J::str(image_dir.to_string_lossy().to_string()),
        ),
        (
            "image_manifest_sha256".to_string(),
            J::str(sha256_file(&manifest_path).unwrap_or_default()),
        ),
        (
            "image_freeze_digest".to_string(),
            image_manifest
                .get("freeze_digest")
                .cloned()
                .unwrap_or(J::Null),
        ),
        (
            "server_bin".to_string(),
            J::str(server_bin.to_string_lossy().to_string()),
        ),
        (
            "server_bin_sha256".to_string(),
            J::str(if server_bin.is_file() {
                sha256_file(&server_bin).unwrap_or_default()
            } else {
                String::new()
            }),
        ),
        ("max_workers".to_string(), J::int(server_config.0)),
        ("memory_budget_mb".to_string(), J::int(server_config.1)),
        ("per_worker_memory_mb".to_string(), J::int(server_config.2)),
        ("job_count".to_string(), J::int(descriptors.len() as i64)),
        (
            "deterministic_results_digest".to_string(),
            J::str(digest.clone()),
        ),
    ];
    let mut det_members = manifest_base.clone();
    det_members.push(("jobs".to_string(), J::Arr(deterministic_records)));
    let det_manifest = J::obj(det_members);
    let mut full_members = manifest_base;
    full_members.push(("jobs".to_string(), J::Arr(full_records)));
    let timing = J::obj([
        ("batch_wall_s", J::Float((batch_wall * 1e6).round() / 1e6)),
        (
            "fork_ready_wall_s",
            ready_wall
                .map(|v| J::Float((v * 1e6).round() / 1e6))
                .unwrap_or(J::Null),
        ),
        (
            "batch_begin",
            response.get("begin").cloned().unwrap_or(J::Null),
        ),
        ("batch_end", response.get("end").cloned().unwrap_or(J::Null)),
    ]);
    full_members.push(("timing".to_string(), timing));
    let full_manifest = J::obj(full_members);
    let det_path = workdir.join("batch-manifest.deterministic.json");
    let full_path = workdir.join("batch-manifest.json");
    let _ = fs::write(
        &det_path,
        format!("{}\n", det_manifest.dumps_pretty(2, true, true)),
    );
    let _ = fs::write(
        &full_path,
        format!("{}\n", full_manifest.dumps_pretty(2, true, true)),
    );
    println!(
        "SEALED_CLEAN_BATCH_RESULT batch_id={batch_id} job_count={} status={} results_digest={digest} batch_wall_s={batch_wall:.6} manifest={}",
        descriptors.len(),
        if all_ok { "checked" } else { "failed" },
        det_path.display()
    );
    if all_ok {
        0
    } else {
        1
    }
}

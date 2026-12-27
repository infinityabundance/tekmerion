//! Native port of `tools/sealed_perf_gate.py` (T11.131.6g).
//!
//! Fail-closed sealed performance regression and assurance gate.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::tools::acceleration_policy::{self as ap, PolicyRefusal};
use crate::tools::gov_util;
use crate::tools::instruction_sim_cache::{self as isc, CacheContext, InstructionSimCache};
use crate::tools::lemma_cache::{self as lc, LemmaCache, LemmaContext};
use crate::tools::library_trust_guard;
use crate::tools::proof_access;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sealed_clean_capture as scc;
use crate::tools::sealed_clean_image;
use crate::tools::sha256;

pub const PROTOCOL: &str = "tekmerion-sealed-performance-assurance-gate";
pub const SCHEMA: &str = "tekmerion.sealed-performance-assurance-gate/v1";
pub const CANDIDATE_SCHEMA: &str = "tekmerion.sealed-performance-gate-candidate/v1";
pub const BENCH_SCHEMA: &str = "tekmerion.incremental-dsfb-bench/1";
pub const MAX_CAP_GB: i64 = 16;
pub const MAX_EVIDENCE_BLOB_BYTES: i64 = 8 * 1024 * 1024;
pub const MAX_OUTPUT_EXCERPT: usize = 2400;

pub const REQUIRED_FIELDS: [&str; 12] = [
    "accepted_obligations_no_regressions",
    "mathematical_conclusions_unchanged",
    "certificate_validity_independently_checked",
    "canonical_evidence_reproducible",
    "permitted_dependencies_unchanged",
    "sealed_information_flow_no_new_channels",
    "task_isolation_preserved",
    "contamination_tests_pass",
    "cold_and_warm_benchmarks_reported",
    "peak_memory_measured",
    "improvement_statistically_supported",
    "g3_soundness_obligations_preserved_or_strengthened",
];

pub const EXPECTED_ATTACK_TESTS: [&str; 11] = [
    "test_prohibited_theorem_names_attack_refused",
    "test_poisoned_caches_refused_by_loaders_and_checker",
    "test_modified_image_manifests_refused",
    "test_inherited_file_descriptor_attack_refused",
    "test_shared_temp_directory_and_private_scratch_attacks_refused",
    "test_environment_variable_attacks_refused",
    "test_cross_worker_communication_attack_refused",
    "test_cross_task_cache_entries_refused",
    "test_mont_help_preloaded_image_attack_refused",
    "test_sealed_cache_hit_without_valid_provenance_refused",
    "test_firing_control_cached_vs_uncached_rows_identical",
];

pub const CONTAMINATION_MODULES: [&str; 6] = [
    "tests.test_acceleration_policy",
    "tests.test_instruction_sim_cache",
    "tests.test_lemma_cache",
    "tests.test_sealed_clean_image",
    "tests.test_sealed_clean_batch",
    "tests.test_mont_help_preloaded_image",
];

pub const G3_OBLIGATION_IDS: [&str; 7] = [
    "ALE.01",
    "ALE.04",
    "IX.16",
    "IX.43",
    "TELOS.017",
    "XI.D.4",
    "XI.F.1",
];
pub const G3_ISSUANCE_GATES: [&str; 3] = ["G02", "G03", "G07"];
pub const FORBIDDEN_CHANNEL_PATTERNS: [&str; 11] = [
    r"\bstd::net\b",
    r"\bTcpStream\b",
    r"\bTcpListener\b",
    r"\bUdpSocket\b",
    r"\bUnixStream\b",
    r"\bUnixDatagram\b",
    r"\bstd::process::Command\b",
    r"\bprocess::Command\b",
    r"\bCommand::new\b",
    r"\bstd::env::var\b",
    r"\benv::var\b",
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

fn jval<'a>(value: &'a J, key: &str) -> Option<&'a J> {
    value.get(key)
}

fn jstr(value: &J, key: &str) -> String {
    value
        .get(key)
        .map(|v| match v {
            J::Null => String::new(),
            other => other.py_str(),
        })
        .unwrap_or_default()
}

fn jget(value: &J, key: &str) -> J {
    value.get(key).cloned().unwrap_or(J::Null)
}

pub fn j_equal(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Null, J::Null) => true,
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Str(x), J::Str(y)) => x == y,
        (J::Int(x), J::Int(y)) => x == y,
        (J::UInt(x), J::UInt(y)) => x == y,
        (J::Int(x), J::UInt(y)) => *x >= 0 && *x as u64 == *y,
        (J::UInt(x), J::Int(y)) => *y >= 0 && *x == *y as u64,
        (J::Float(x), J::Float(y)) => x == y,
        (J::Arr(x), J::Arr(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(l, r)| j_equal(l, r))
        }
        (J::Obj(x), J::Obj(y)) => {
            if x.len() != y.len() {
                return false;
            }
            x.iter()
                .all(|(k, v)| y.iter().any(|(k2, v2)| k == k2 && j_equal(v, v2)))
        }
        (J::IntKeyObj(x), J::IntKeyObj(y)) => {
            if x.len() != y.len() {
                return false;
            }
            x.iter()
                .all(|(k, v)| y.iter().any(|(k2, v2)| k == k2 && j_equal(v, v2)))
        }
        _ => false,
    }
}

pub fn j_equal_opt(a: Option<&J>, b: Option<&J>) -> bool {
    match (a, b) {
        (None, None) => true,
        (None, Some(J::Null)) | (Some(J::Null), None) => true,
        (Some(x), Some(y)) => j_equal(x, y),
        _ => false,
    }
}

pub fn relpath(path: &Path, root: &Path) -> String {
    let root_real = gov_util::realpath_py(root);
    let path_real = gov_util::realpath_py(path);
    match path_real.strip_prefix(&root_real) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

pub fn excerpt(text: &str, limit: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= limit {
        return text.to_string();
    }
    let head: String = chars[..limit].iter().collect();
    format!("{head}\n...[truncated {} chars]", chars.len() - limit)
}

pub fn parse_peak_rss(text: &str) -> Option<i64> {
    let idx = text.find("peak_rss_kb=")?;
    let rest = &text[idx + "peak_rss_kb=".len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

pub fn field(status: &str, reason: &str, claim: J, detail: &str, evidence: J) -> Result<J, String> {
    if !["pass", "fail", "no-claim"].contains(&status) {
        return Err(format!(
            "invalid gate field status {}",
            gov_util::py_repr(status)
        ));
    }
    if status == "no-claim" && (!claim.is_null() || reason.is_empty()) {
        return Err("no-claim requires claim=null and a non-empty reason".to_string());
    }
    Ok(J::obj([
        ("status", J::str(status.to_string())),
        ("ok", J::Bool(status == "pass" || status == "no-claim")),
        ("claim", claim),
        ("reason", J::str(reason.to_string())),
        ("detail", J::str(detail.to_string())),
        ("evidence", evidence),
    ]))
}

pub fn pass_field(evidence: J) -> J {
    field("pass", "", J::Null, "", evidence).unwrap()
}

pub fn fail_field(reason: &str, evidence: J) -> J {
    field("fail", reason, J::Null, "", evidence).unwrap()
}

fn gate_error_field(message: &str, reason: &str) -> J {
    field(
        "fail",
        reason,
        J::Null,
        &format!("GateError: {message}"),
        J::obj([
            ("error_type", J::str("GateError")),
            ("message", J::str(message.to_string())),
        ]),
    )
    .unwrap()
}

pub fn sibling_env(workdir: &Path) -> BTreeMap<String, String> {
    let tmp = workdir.join("tmp");
    let _ = fs::create_dir_all(&tmp);
    let _ = fs::set_permissions(&tmp, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let mut env = BTreeMap::new();
    env.insert(
        "PATH".to_string(),
        std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string()),
    );
    env.insert("HOME".to_string(), tmp.to_string_lossy().to_string());
    env.insert("TMPDIR".to_string(), tmp.to_string_lossy().to_string());
    env.insert("LANG".to_string(), "C".to_string());
    env.insert("LC_ALL".to_string(), "C".to_string());
    let home = std::env::var("HOME").unwrap_or_default();
    for (key, default) in [
        ("RUSTUP_HOME", PathBuf::from(&home).join(".rustup")),
        ("CARGO_HOME", PathBuf::from(&home).join(".cargo")),
    ] {
        if let Ok(value) = std::env::var(key) {
            env.insert(key.to_string(), value);
        } else if default.is_dir() {
            env.insert(key.to_string(), default.to_string_lossy().to_string());
        }
    }
    env
}

fn shell_quote(text: &str) -> String {
    if text.is_empty() {
        return "''".to_string();
    }
    let safe = text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c));
    if safe {
        return text.to_string();
    }
    format!("'{}'", text.replace('\'', "'\\''"))
}

pub struct RunResult {
    pub record: J,
    pub raw_stdout: String,
    pub raw_stderr: String,
}

fn read_pipe(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = pipe.read_to_end(&mut buf);
        buf
    })
}

#[allow(clippy::too_many_arguments)]
pub fn run_command(
    argv: &[String],
    root: &Path,
    cwd: &Path,
    env: &BTreeMap<String, String>,
    timeout: i64,
    commands: Option<&mut Vec<J>>,
    label: &str,
    record_output: bool,
) -> RunResult {
    let start = Instant::now();
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .current_dir(cwd)
        .env_clear()
        .envs(env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    match cmd.spawn() {
        Ok(mut child) => {
            let pid = child.id() as i64;
            let stdout_pipe = child.stdout.take().unwrap();
            let stderr_pipe = child.stderr.take().unwrap();
            let out_handle = read_pipe(stdout_pipe);
            let err_handle = read_pipe(stderr_pipe);
            let deadline = Instant::now() + std::time::Duration::from_secs(timeout.max(1) as u64);
            let mut timed_out = false;
            let mut rc_opt: Option<i64> = None;
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        rc_opt = Some(status.code().unwrap_or(1) as i64);
                        break;
                    }
                    Ok(None) => {
                        if Instant::now() >= deadline {
                            timed_out = true;
                            unsafe {
                                libc::kill(-(pid as i32), libc::SIGKILL);
                            }
                            let _ = child.wait();
                            rc_opt = None;
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
            let stdout =
                String::from_utf8_lossy(&out_handle.join().unwrap_or_default()).into_owned();
            let stderr =
                String::from_utf8_lossy(&err_handle.join().unwrap_or_default()).into_owned();
            let elapsed_ns = start.elapsed().as_nanos() as u64;
            let elapsed_s = ((elapsed_ns as f64) / 1e9 * 1e6).round() / 1e6;
            let peak = parse_peak_rss(&stderr);
            let record = J::obj([
                ("label", J::str(label.to_string())),
                (
                    "command",
                    J::str(
                        argv.iter()
                            .map(|a| shell_quote(a))
                            .collect::<Vec<_>>()
                            .join(" "),
                    ),
                ),
                ("cwd", J::str(relpath(cwd, root))),
                ("rc", rc_opt.map(J::int).unwrap_or(J::Null)),
                ("timed_out", J::Bool(timed_out)),
                ("elapsed_s", J::Float(elapsed_s)),
                ("elapsed_ns", J::int(elapsed_ns as i64)),
                ("pid", J::int(pid)),
                ("peak_rss_kb", peak.map(J::int).unwrap_or(J::Null)),
                (
                    "stdout",
                    J::str(if record_output {
                        excerpt(&stdout, MAX_OUTPUT_EXCERPT)
                    } else {
                        String::new()
                    }),
                ),
                (
                    "stderr",
                    J::str(if record_output {
                        excerpt(&stderr, MAX_OUTPUT_EXCERPT)
                    } else {
                        String::new()
                    }),
                ),
            ]);
            if let Some(list) = commands {
                list.push(record.clone());
            }
            RunResult {
                record,
                raw_stdout: stdout,
                raw_stderr: stderr,
            }
        }
        Err(error) => {
            let elapsed_ns = start.elapsed().as_nanos() as u64;
            let elapsed_s = ((elapsed_ns as f64) / 1e9 * 1e6).round() / 1e6;
            let record = J::obj([
                ("label", J::str(label.to_string())),
                (
                    "command",
                    J::str(
                        argv.iter()
                            .map(|a| shell_quote(a))
                            .collect::<Vec<_>>()
                            .join(" "),
                    ),
                ),
                ("cwd", J::str(relpath(cwd, root))),
                ("rc", J::int(127)),
                ("timed_out", J::Bool(false)),
                ("elapsed_s", J::Float(elapsed_s)),
                ("elapsed_ns", J::int(elapsed_ns as i64)),
                ("pid", J::int(-1)),
                ("peak_rss_kb", J::Null),
                ("stdout", J::str(String::new())),
                ("stderr", J::str(format!("OSError: {error}"))),
            ]);
            if let Some(list) = commands {
                list.push(record.clone());
            }
            RunResult {
                record,
                raw_stdout: String::new(),
                raw_stderr: format!("OSError: {error}"),
            }
        }
    }
}

pub fn git_run(root: &Path, args: &[&str], check: bool) -> Result<(i32, Vec<u8>, Vec<u8>), String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("git failed: {e}"))?;
    let rc = output.status.code().unwrap_or(1);
    if check && rc != 0 {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok((rc, output.stdout, output.stderr))
}

pub fn git_show(root: &Path, ref_name: &str, rel: &str) -> Option<Vec<u8>> {
    let (rc, stdout, _) = git_run(root, &["show", &format!("{ref_name}:{rel}")], false).ok()?;
    if rc != 0 {
        None
    } else {
        Some(stdout)
    }
}

pub fn git_resolve(root: &Path, ref_name: &str) -> Result<String, String> {
    let (_, stdout, _) = git_run(
        root,
        &["rev-parse", "--verify", &format!("{ref_name}^{{commit}}")],
        true,
    )?;
    Ok(String::from_utf8_lossy(&stdout).trim().to_string())
}

pub fn git_changed_paths(
    root: &Path,
    base_ref: &str,
    path: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut args = vec!["diff", "--name-only", base_ref];
    if let Some(p) = path {
        args.push("--");
        args.push(p);
    }
    let (_, stdout, _) = git_run(root, &args, true)?;
    let mut changed: BTreeSet<String> = String::from_utf8_lossy(&stdout)
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if let Some(p) = path {
        let (_, stdout, _) = git_run(
            root,
            &["ls-files", "--others", "--exclude-standard", "--", p],
            true,
        )?;
        for line in String::from_utf8_lossy(&stdout).lines() {
            let item = line.trim();
            if !item.is_empty() {
                changed.insert(item.to_string());
            }
        }
    }
    Ok(changed.into_iter().collect())
}

fn parse_json_text(text: &str) -> Result<J, String> {
    py_json::parse(text, ParseOptions::relaxed()).map_err(|e| format!("{e:?}"))
}

pub fn load_candidate(path: &Path, root: &Path) -> Result<J, String> {
    if !path.is_file() {
        return Err(format!("candidate manifest missing: {}", path.display()));
    }
    let text =
        fs::read_to_string(path).map_err(|e| format!("candidate manifest unreadable: {e}"))?;
    let data = parse_json_text(&text).map_err(|e| format!("candidate manifest unreadable: {e}"))?;
    if data.as_obj().is_none() {
        return Err("candidate manifest root must be an object".to_string());
    }
    if data.get("protocol").and_then(J::as_str) != Some(CANDIDATE_SCHEMA) {
        return Err(format!(
            "candidate protocol must be {}, got {}",
            gov_util::py_repr(CANDIDATE_SCHEMA),
            gov_util::py_repr(
                &data
                    .get("protocol")
                    .map(J::py_str)
                    .unwrap_or_else(|| "None".to_string())
            )
        ));
    }
    if data.get("kind").and_then(J::as_str) != Some("incremental_dsfb") {
        return Err(format!(
            "unsupported candidate kind {}",
            gov_util::py_repr(
                &data
                    .get("kind")
                    .map(J::py_str)
                    .unwrap_or_else(|| "None".to_string())
            )
        ));
    }
    if data.get("mode").and_then(J::as_str) != Some("sealed") {
        return Err("gate candidate must run in sealed mode".to_string());
    }
    if data.get("cap_gb").and_then(J::as_i64) != Some(MAX_CAP_GB) {
        return Err(format!("candidate cap_gb must be {MAX_CAP_GB}"));
    }
    let parallel = data.get("parallel_heavy_processes");
    let parallel_bad = matches!(parallel, Some(J::Bool(true)))
        || !matches!(
            parallel,
            Some(J::Bool(false)) | Some(J::Int(1)) | Some(J::UInt(1))
        );
    if parallel_bad {
        return Err("candidate must declare a single heavy process".to_string());
    }
    for key in ["name", "base_ref", "task_id", "optimization"] {
        let present = data
            .get(key)
            .map(|v| match v {
                J::Null => false,
                J::Str(s) => !s.is_empty(),
                _ => true,
            })
            .unwrap_or(false);
        if !present {
            return Err(format!(
                "candidate missing required field {}",
                gov_util::py_repr(key)
            ));
        }
    }
    let opt = data.get("optimization").unwrap();
    if opt.as_obj().is_none() {
        return Err("candidate optimization must be an object".to_string());
    }
    let required_opt = [
        "tool",
        "native_check",
        "system",
        "candidates",
        "schedule",
        "optimized_mode",
        "baseline_mode",
        "samples",
        "warmup",
        "iterations",
        "committed_baseline_report",
    ];
    for key in required_opt {
        let missing = match opt.get(key) {
            None | Some(J::Null) => true,
            Some(J::Str(s)) => s.is_empty(),
            _ => false,
        };
        if missing {
            return Err(format!(
                "candidate optimization missing {}",
                gov_util::py_repr(key)
            ));
        }
    }
    if j_equal(
        opt.get("optimized_mode").unwrap(),
        opt.get("baseline_mode").unwrap(),
    ) {
        return Err("optimized_mode and baseline_mode must differ".to_string());
    }
    if opt.get("samples").and_then(J::as_i64).unwrap_or(0) < 3 {
        return Err("samples must be >= 3 for a paired sign test".to_string());
    }
    if opt.get("warmup").and_then(J::as_i64).unwrap_or(0) < 0
        || opt.get("iterations").and_then(J::as_i64).unwrap_or(0) < 1
    {
        return Err("warmup must be >= 0 and iterations >= 1".to_string());
    }
    for key in [
        "tool",
        "native_check",
        "system",
        "candidates",
        "committed_baseline_report",
    ] {
        let raw = opt.get(key).map(J::py_str).unwrap_or_default();
        let value = Path::new(&raw);
        if value.is_absolute() {
            return Err(format!("candidate path {key} must be repository-relative"));
        }
        if !root.join(value).is_file() {
            return Err(format!("candidate {key} file missing: {raw}"));
        }
    }
    Ok(data)
}

pub fn parse_csv_rows(text: &str) -> Vec<BTreeMap<String, String>> {
    crate::tools::csv::parse_dicts(text).unwrap_or_default()
}

pub fn check_accepted_obligations(root: &Path, base_ref: &str) -> J {
    let result = (|| -> Result<J, String> {
        let base_cov_bytes = git_show(root, base_ref, "research/axis-a/coverage.csv")
            .ok_or_else(|| "base coverage.csv missing".to_string())?;
        let base_cov_text = String::from_utf8_lossy(&base_cov_bytes).into_owned();
        let base_cov = parse_csv_rows(&base_cov_text);
        let current_cov_text = fs::read_to_string(root.join("research/axis-a/coverage.csv"))
            .map_err(|e| format!("{e}"))?;
        let current_cov = parse_csv_rows(&current_cov_text);
        let base_by_task: BTreeMap<String, BTreeMap<String, String>> = base_cov
            .into_iter()
            .filter_map(|row| row.get("task").cloned().map(|t| (t, row)))
            .collect();
        let cur_by_task: BTreeMap<String, BTreeMap<String, String>> = current_cov
            .iter()
            .filter_map(|row| row.get("task").cloned().map(|t| (t, row.clone())))
            .collect();
        let base_accepted: Vec<String> = base_by_task
            .iter()
            .filter(|(_, row)| row.get("status").map(|s| s.as_str()) == Some("official_accepted"))
            .map(|(t, _)| t.clone())
            .collect();
        let current_accepted: Vec<String> = cur_by_task
            .iter()
            .filter(|(_, row)| row.get("status").map(|s| s.as_str()) == Some("official_accepted"))
            .map(|(t, _)| t.clone())
            .collect();
        let regressions: Vec<String> = base_accepted
            .iter()
            .filter(|task| {
                cur_by_task
                    .get(*task)
                    .map(|r| r.get("status").map(|s| s.as_str()) != Some("official_accepted"))
                    .unwrap_or(true)
            })
            .cloned()
            .collect();
        let removed_tasks: Vec<String> = base_by_task
            .keys()
            .filter(|t| !cur_by_task.contains_key(*t))
            .cloned()
            .collect();
        let summary_text = fs::read_to_string(root.join("research/axis-a/coverage-summary.json"))
            .map_err(|e| format!("{e}"))?;
        let summary_doc = parse_json_text(&summary_text)?;
        let official_failure = current_cov
            .iter()
            .filter(|r| r.get("status").map(|s| s.as_str()) == Some("official_failure"))
            .count() as i64;
        let superseded = current_cov
            .iter()
            .filter(|r| r.get("status").map(|s| s.as_str()) == Some("superseded"))
            .count() as i64;
        let summary_matches = summary_doc.get("official_accepted").and_then(J::as_i64)
            == Some(current_accepted.len() as i64)
            && summary_doc.get("official_failure").and_then(J::as_i64) == Some(official_failure)
            && summary_doc.get("superseded").and_then(J::as_i64) == Some(superseded);
        let base_obl_bytes = git_show(root, base_ref, "research/obligations.json")
            .ok_or_else(|| "base obligations.json missing".to_string())?;
        let base_obl_doc = parse_json_text(&String::from_utf8_lossy(&base_obl_bytes))?;
        let base_obl = base_obl_doc
            .get("obligations")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let cur_obl_text = fs::read_to_string(root.join("research/obligations.json"))
            .map_err(|e| format!("{e}"))?;
        let cur_obl_doc = parse_json_text(&cur_obl_text)?;
        let cur_obl = cur_obl_doc
            .get("obligations")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let cur_by_id: BTreeMap<String, J> = cur_obl
            .iter()
            .filter_map(|e| {
                e.get("id")
                    .and_then(J::as_str)
                    .map(|id| (id.to_string(), e.clone()))
            })
            .collect();
        let rank = |state: Option<&str>| -> i64 {
            match state {
                Some("OPEN") => 1,
                Some("AWAITING_REVIEW") => 2,
                Some("SATISFIED") => 3,
                _ => 0,
            }
        };
        let obl_missing: Vec<String> = base_obl
            .iter()
            .filter_map(|e| {
                let id = e.get("id").and_then(J::as_str)?;
                if cur_by_id.contains_key(id) {
                    None
                } else {
                    Some(id.to_string())
                }
            })
            .collect();
        let mut obl_downgraded = Vec::new();
        for entry in &base_obl {
            let Some(ident) = entry.get("id").and_then(J::as_str) else {
                continue;
            };
            let base_state = entry.get("state").and_then(J::as_str);
            let Some(cur) = cur_by_id.get(ident) else {
                continue;
            };
            let cur_state = cur.get("state").and_then(J::as_str);
            if rank(cur_state) < rank(base_state) {
                obl_downgraded.push(format!(
                    "{ident}:{}->{}",
                    base_state.unwrap_or("None"),
                    cur_state.unwrap_or("None")
                ));
            }
        }
        let ok = regressions.is_empty()
            && removed_tasks.is_empty()
            && summary_matches
            && obl_missing.is_empty()
            && obl_downgraded.is_empty();
        let detail = J::obj([
            ("base_accepted", J::int(base_accepted.len() as i64)),
            ("current_accepted", J::int(current_accepted.len() as i64)),
            (
                "regressions",
                J::Arr(regressions.into_iter().map(J::str).collect()),
            ),
            (
                "removed_tasks",
                J::Arr(removed_tasks.into_iter().map(J::str).collect()),
            ),
            ("coverage_summary_matches_csv", J::Bool(summary_matches)),
            ("obligations", J::int(base_obl.len() as i64)),
            (
                "obligations_missing",
                J::Arr(obl_missing.into_iter().map(J::str).collect()),
            ),
            (
                "obligations_downgraded",
                J::Arr(obl_downgraded.into_iter().map(J::str).collect()),
            ),
        ]);
        Ok(if ok {
            pass_field(detail)
        } else {
            fail_field("accepted-obligation-regression-or-ledger-drift", detail)
        })
    })();
    result.unwrap_or_else(|e| gate_error_field(&e, "check-error"))
}

fn g3_related_obligation(entry: &J) -> bool {
    if let Some(id) = entry.get("id").and_then(J::as_str) {
        if G3_OBLIGATION_IDS.contains(&id) {
            return true;
        }
    }
    let text = format!("{}\n{}", jstr(entry, "title"), jstr(entry, "acceptance"));
    [
        "G3",
        "ALE.09",
        "executable-level refinement",
        "Executable-level soundness",
        "executable refinement",
    ]
    .iter()
    .any(|token| text.contains(token))
}

pub fn check_g3(root: &Path, base_ref: &str) -> J {
    let result = (|| -> Result<J, String> {
        let base_a_bytes = git_show(root, base_ref, "research/assumptions.json")
            .ok_or_else(|| "base assumptions.json missing".to_string())?;
        let base_a = parse_json_text(&String::from_utf8_lossy(&base_a_bytes))?;
        let cur_a = parse_json_text(
            &fs::read_to_string(root.join("research/assumptions.json"))
                .map_err(|e| format!("{e}"))?,
        )?;
        let base_entries = base_a
            .get("entries")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let cur_entries = cur_a
            .get("entries")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let base_a6 = base_entries
            .iter()
            .find(|e| e.get("id").and_then(J::as_str) == Some("A6"))
            .cloned()
            .ok_or_else(|| "A6 (G3 executable refinement) assumption missing".to_string())?;
        let cur_a6 = cur_entries
            .iter()
            .find(|e| e.get("id").and_then(J::as_str) == Some("A6"))
            .cloned()
            .ok_or_else(|| "A6 (G3 executable refinement) assumption missing".to_string())?;
        if !j_equal(&base_a6, &cur_a6) {
            return Err(
                "A6 assumption changed without reviewed strengthening evidence".to_string(),
            );
        }
        let base_g_bytes = git_show(root, base_ref, "research/issuance-gates.json")
            .ok_or_else(|| "base issuance-gates.json missing".to_string())?;
        let base_g = parse_json_text(&String::from_utf8_lossy(&base_g_bytes))?;
        let cur_g = parse_json_text(
            &fs::read_to_string(root.join("research/issuance-gates.json"))
                .map_err(|e| format!("{e}"))?,
        )?;
        let gate_map = |doc: &J| -> BTreeMap<String, J> {
            doc.get("gates")
                .and_then(J::as_arr)
                .map(|gates| {
                    gates
                        .iter()
                        .filter_map(|g| {
                            g.get("id")
                                .and_then(J::as_str)
                                .map(|id| (id.to_string(), g.clone()))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let base_gates = gate_map(&base_g);
        let cur_gates = gate_map(&cur_g);
        let mut gate_details: Vec<(String, J)> = Vec::new();
        let mut gate_failures: Vec<String> = Vec::new();
        let status_rank = |status: Option<&str>| -> i64 {
            match status {
                Some("unsatisfied") => 0,
                Some("partial") => 1,
                Some("satisfied") => 2,
                _ => -1,
            }
        };
        for gid in G3_ISSUANCE_GATES {
            let (Some(base_gate), Some(cur_gate)) = (base_gates.get(gid), cur_gates.get(gid))
            else {
                gate_failures.push(format!("{gid}:missing"));
                continue;
            };
            let base_status = base_gate.get("status").and_then(J::as_str);
            let cur_status = cur_gate.get("status").and_then(J::as_str);
            let base_rank = status_rank(base_status);
            let cur_rank = status_rank(cur_status);
            let strengthened = cur_rank > base_rank;
            let preserved = cur_status == base_status
                && j_equal_opt(
                    base_gate.get("status_reason"),
                    cur_gate.get("status_reason"),
                );
            gate_details.push((
                gid.to_string(),
                J::obj([
                    ("base_status", J::str(base_status.unwrap_or("None"))),
                    ("current_status", J::str(cur_status.unwrap_or("None"))),
                    ("preserved", J::Bool(preserved)),
                    ("strengthened", J::Bool(strengthened)),
                ]),
            ));
            if cur_rank < base_rank || (cur_rank == base_rank && !preserved) {
                gate_failures.push(format!(
                    "{gid}:{}->{}:reason-or-status-weakened",
                    base_status.unwrap_or("None"),
                    cur_status.unwrap_or("None")
                ));
            }
        }
        let base_o_bytes = git_show(root, base_ref, "research/obligations.json")
            .ok_or_else(|| "base obligations.json missing".to_string())?;
        let base_o = parse_json_text(&String::from_utf8_lossy(&base_o_bytes))?;
        let cur_o = parse_json_text(
            &fs::read_to_string(root.join("research/obligations.json"))
                .map_err(|e| format!("{e}"))?,
        )?;
        let base_obls = base_o
            .get("obligations")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let cur_obls = cur_o
            .get("obligations")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let cur_obl_map: BTreeMap<String, J> = cur_obls
            .iter()
            .filter_map(|e| {
                e.get("id")
                    .and_then(J::as_str)
                    .map(|id| (id.to_string(), e.clone()))
            })
            .collect();
        let obl_rank = |state: Option<&str>| -> i64 {
            match state {
                Some("OPEN") => 1,
                Some("AWAITING_REVIEW") => 2,
                Some("SATISFIED") => 3,
                _ => 0,
            }
        };
        let mut g3_ids = Vec::new();
        let mut obl_failures = Vec::new();
        let mut strengthened_count = 0i64;
        for entry in &base_obls {
            if !g3_related_obligation(entry) {
                continue;
            }
            let ident = entry
                .get("id")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            g3_ids.push(ident.clone());
            let Some(cur) = cur_obl_map.get(&ident) else {
                obl_failures.push(format!("{ident}:missing"));
                continue;
            };
            let base_rank = obl_rank(entry.get("state").and_then(J::as_str));
            let cur_rank = obl_rank(cur.get("state").and_then(J::as_str));
            if cur_rank < base_rank {
                obl_failures.push(format!("{ident}:state-downgraded"));
            } else if cur_rank > base_rank {
                strengthened_count += 1;
            } else if !j_equal_opt(entry.get("acceptance_digest"), cur.get("acceptance_digest")) {
                obl_failures.push(format!("{ident}:acceptance-changed-without-state-upgrade"));
            }
        }
        let base_f_bytes = git_show(root, base_ref, "research/fault-model.json")
            .ok_or_else(|| "base fault-model.json missing".to_string())?;
        let base_f = parse_json_text(&String::from_utf8_lossy(&base_f_bytes))?;
        let cur_f = parse_json_text(
            &fs::read_to_string(root.join("research/fault-model.json"))
                .map_err(|e| format!("{e}"))?,
        )?;
        let base_faults = base_f
            .get("entries")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let cur_faults = cur_f
            .get("entries")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let cur_fault_map: BTreeMap<String, J> = cur_faults
            .iter()
            .filter_map(|e| {
                e.get("id")
                    .and_then(J::as_str)
                    .map(|id| (id.to_string(), e.clone()))
            })
            .collect();
        let mut fault_failures = Vec::new();
        let mut fault_ids = Vec::new();
        for entry in &base_faults {
            let text = entry.dumps_default(false);
            if !text.contains("G3") && !text.contains("A6") {
                continue;
            }
            let Some(id) = entry.get("id").and_then(J::as_str) else {
                continue;
            };
            fault_ids.push(id.to_string());
            if cur_fault_map.get(id).map(|c| j_equal(c, entry)) != Some(true) {
                fault_failures.push(id.to_string());
            }
        }
        let mut g3_ids_sorted = g3_ids;
        g3_ids_sorted.sort();
        let mut fault_ids_sorted = fault_ids;
        fault_ids_sorted.sort();
        let ok = gate_failures.is_empty() && obl_failures.is_empty() && fault_failures.is_empty();
        let evidence = J::obj([
            ("assumption_A6_preserved", J::Bool(true)),
            ("issuance_gates", J::obj(gate_details)),
            (
                "issuance_failures",
                J::Arr(gate_failures.iter().cloned().map(J::str).collect()),
            ),
            (
                "g3_obligations",
                J::Arr(g3_ids_sorted.into_iter().map(J::str).collect()),
            ),
            ("g3_obligations_strengthened", J::int(strengthened_count)),
            (
                "g3_obligation_failures",
                J::Arr(obl_failures.iter().cloned().map(J::str).collect()),
            ),
            (
                "g3_fault_entries",
                J::Arr(fault_ids_sorted.into_iter().map(J::str).collect()),
            ),
            (
                "g3_fault_failures",
                J::Arr(fault_failures.iter().cloned().map(J::str).collect()),
            ),
        ]);
        Ok(if ok {
            pass_field(evidence)
        } else {
            fail_field("g3-obligation-weakened-or-missing", evidence)
        })
    })();
    result.unwrap_or_else(|e| gate_error_field(&e, "check-error"))
}

pub fn cargo_packages_from_text(text: &str) -> Vec<(String, String)> {
    let mut packages: Vec<(String, String)> = Vec::new();
    let mut in_package = false;
    let mut name = String::new();
    let mut version = String::new();
    let flush = |packages: &mut Vec<(String, String)>, name: &mut String, version: &mut String| {
        if !name.is_empty() && !version.is_empty() {
            packages.push((name.clone(), version.clone()));
        }
        name.clear();
        version.clear();
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line == "[[package]]" {
            if in_package {
                flush(&mut packages, &mut name, &mut version);
            }
            in_package = true;
            continue;
        }
        if line.starts_with('[') && !line.starts_with("[[package]]") {
            if in_package {
                flush(&mut packages, &mut name, &mut version);
                in_package = false;
            }
            continue;
        }
        if !in_package {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim().trim_matches('"').to_string();
            if key == "name" {
                name = value;
            } else if key == "version" {
                version = value;
            }
        }
    }
    if in_package {
        flush(&mut packages, &mut name, &mut version);
    }
    packages.sort();
    packages
}

pub fn check_permitted_dependencies(root: &Path, base_ref: &str, candidate: &J) -> J {
    let result = (|| -> Result<J, String> {
        let pinned = [
            "Cargo.toml",
            "Cargo.lock",
            "research/sealed/frozen.json",
            "research/sealed/sealed-clean/allowlist.json",
            "research/sealed/sealed-clean/manifest.arm.json",
            "research/sealed/sealed-clean/manifest.x86.json",
            "research/sealed/sealed-clean/meta.arm.ml",
            "research/sealed/sealed-clean/meta.x86.ml",
        ];
        let mut changed_pins = Vec::new();
        for rel in pinned {
            let base_data = git_show(root, base_ref, rel);
            let current_path = root.join(rel);
            if base_data.is_none() || !current_path.is_file() {
                changed_pins.push(format!("{rel}:missing"));
                continue;
            }
            let current_sha = sha256_file(&current_path).unwrap_or_default();
            if sha256_bytes(&base_data.unwrap()) != current_sha {
                changed_pins.push(rel.to_string());
            }
        }
        let lock_text = fs::read_to_string(root.join("Cargo.lock")).map_err(|e| format!("{e}"))?;
        let packages = cargo_packages_from_text(&lock_text);
        let frozen = parse_json_text(
            &fs::read_to_string(root.join("research/sealed/frozen.json"))
                .map_err(|e| format!("{e}"))?,
        )?;
        let frozen_closure = frozen.get("dependency_closure").cloned().unwrap_or(J::Null);
        let packages_j = J::obj(
            packages
                .iter()
                .map(|(n, v)| {
                    (
                        format!("{n}@{v}"),
                        J::obj([("name", J::str(n.clone())), ("version", J::str(v.clone()))]),
                    )
                })
                .collect::<Vec<_>>(),
        );
        let _ = packages_j;
        let packages_arr = J::Arr(
            packages
                .iter()
                .map(|(n, v)| J::obj([("name", J::str(n.clone())), ("version", J::str(v.clone()))]))
                .collect(),
        );
        let closure_matches = j_equal(&frozen_closure, &packages_arr)
            && frozen.get("dependency_count").and_then(J::as_i64) == Some(packages.len() as i64);
        let mut evidence = J::obj([
            (
                "pinned_changed",
                J::Arr(changed_pins.iter().cloned().map(J::str).collect()),
            ),
            (
                "cargo_lock_sha256",
                J::str(sha256_file(&root.join("Cargo.lock")).unwrap_or_default()),
            ),
            ("dependency_count", J::int(packages.len() as i64)),
            (
                "dependency_closure_matches_frozen",
                J::Bool(closure_matches),
            ),
        ]);
        let frozen_identity_pins = [
            "research/sealed/frozen.json",
            "research/sealed/sealed-clean/allowlist.json",
            "research/sealed/sealed-clean/manifest.arm.json",
            "research/sealed/sealed-clean/manifest.x86.json",
            "research/sealed/sealed-clean/meta.arm.ml",
            "research/sealed/sealed-clean/meta.x86.ml",
        ];
        let src_changed = git_changed_paths(root, base_ref, Some("src"))?;
        let frozen_changed = changed_pins
            .iter()
            .any(|item| frozen_identity_pins.contains(&item.as_str()));
        let non_identity_pins_changed: Vec<String> = changed_pins
            .iter()
            .filter(|item| !frozen_identity_pins.contains(&item.as_str()))
            .cloned()
            .collect();
        let policy =
            ap::load_policy(root, None).map_err(|e| format!("PolicyRefusal: {}", e.reason))?;
        let validate_result = ap::validate_policy(&policy, root, true)
            .map_err(|e| format!("PolicyRefusal: {}", e.reason))?;
        let policy_validate_ok = validate_result.get("ok").and_then(J::as_bool) == Some(true);
        let optional_sources: Vec<String> = candidate
            .get("optimization")
            .and_then(|o| o.get("static_scan_sources"))
            .and_then(J::as_arr)
            .map(|a| a.iter().map(J::py_str).collect())
            .unwrap_or_else(|| {
                vec![candidate
                    .get("optimization")
                    .and_then(|o| o.get("tool"))
                    .map(J::py_str)
                    .unwrap_or_default()]
            });
        let mut path_refs: Vec<J> = Vec::new();
        let mut bad_uses: Vec<String> = Vec::new();
        let standard_roots = ["std", "core", "alloc", "crate", "self", "super"];
        for rel in &optional_sources {
            let src_path = root.join(rel);
            let text = fs::read_to_string(&src_path).map_err(|e| format!("{e}"))?;
            // A source may `use` its own local modules (declared `mod name;` in
            // the same file, with any `#[path]` verified above to exist inside
            // the repository). This is the authoritative declaration in the
            // candidate source itself, not a hand-maintained external list.
            let mut allowed_roots: BTreeSet<String> = standard_roots
                .iter()
                .map(|root| (*root).to_string())
                .collect();
            for line in text.lines() {
                let mut trimmed = line.trim_start();
                if let Some(rest) = trimmed.strip_prefix("pub") {
                    trimmed = rest.trim_start();
                    if let Some(rest) = trimmed.strip_prefix("(crate)") {
                        trimmed = rest.trim_start();
                    } else if let Some(rest) = trimmed.strip_prefix("(super)") {
                        trimmed = rest.trim_start();
                    }
                }
                if let Some(rest) = trimmed.strip_prefix("mod ") {
                    let name: String = rest
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    if !name.is_empty() && rest[name.len()..].trim_start().starts_with(';') {
                        allowed_roots.insert(name);
                    }
                }
            }
            let mut search_from = 0usize;
            while let Some(pos) = text[search_from..].find("#[path") {
                let start = search_from + pos;
                let rest = &text[start..];
                if let Some(eq) = rest.find('=') {
                    let after = rest[eq + 1..].trim_start();
                    if let Some(after_quote) = after.strip_prefix('"') {
                        if let Some(end_quote) = after_quote.find('"') {
                            let raw_path = &after_quote[..end_quote];
                            let target = scc_realpath(
                                &src_path.parent().unwrap_or(Path::new(".")).join(raw_path),
                            );
                            let exists = target.is_file();
                            let inside = target.strip_prefix(&scc_realpath(root)).is_ok();
                            path_refs.push(J::obj([
                                ("source", J::str(rel.clone())),
                                ("path", J::str(raw_path.to_string())),
                                ("exists", J::Bool(exists)),
                                ("inside_repository", J::Bool(inside)),
                            ]));
                            if !exists || !inside {
                                bad_uses.push(format!("bad-path:{rel}:{raw_path}"));
                            }
                        }
                    }
                }
                search_from = start + 6;
            }
            for line in text.lines() {
                let trimmed = line.trim_start();
                if let Some(rest) = trimmed.strip_prefix("use ") {
                    let name: String = rest
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    if !name.is_empty() && !allowed_roots.contains(&name) {
                        bad_uses.push(format!("use:{rel}:{name}"));
                    }
                }
            }
        }
        let mut refreeze_ok = true;
        if !src_changed.is_empty() {
            refreeze_ok = frozen_changed && policy_validate_ok;
            if !refreeze_ok {
                bad_uses.push("src-changed-without-refreeze".to_string());
            }
        } else if frozen_changed {
            refreeze_ok = false;
            bad_uses.push("frozen-changed-without-src-change".to_string());
        }
        evidence.insert(
            "src_changed",
            J::Arr(src_changed.into_iter().map(J::str).collect()),
        );
        evidence.insert("frozen_identity_changed", J::Bool(frozen_changed));
        evidence.insert("policy_validate_ok", J::Bool(policy_validate_ok));
        evidence.insert(
            "manifests_verified",
            validate_result
                .get("manifests_verified")
                .cloned()
                .unwrap_or(J::Null),
        );
        evidence.insert("path_refs", J::Arr(path_refs));
        evidence.insert(
            "dependency_issues",
            J::Arr(bad_uses.iter().cloned().map(J::str).collect()),
        );
        evidence.insert(
            "non_identity_pins_changed",
            J::Arr(
                non_identity_pins_changed
                    .iter()
                    .cloned()
                    .map(J::str)
                    .collect(),
            ),
        );
        let ok = non_identity_pins_changed.is_empty()
            && closure_matches
            && refreeze_ok
            && bad_uses.is_empty();
        Ok(if ok {
            pass_field(evidence)
        } else {
            fail_field(
                "permitted-dependencies-or-frozen-identity-changed",
                evidence,
            )
        })
    })();
    result.unwrap_or_else(|e| gate_error_field(&e, "check-error"))
}

fn scc_realpath(path: &Path) -> PathBuf {
    gov_util::realpath_py(path)
}

fn env_to_j(env: &BTreeMap<String, String>) -> J {
    J::obj(
        env.iter()
            .map(|(k, v)| (k.clone(), J::str(v.clone())))
            .collect::<Vec<_>>(),
    )
}

fn pattern_matches(pattern: &str, text: &str) -> bool {
    // The forbidden channel patterns are simple word/prefix expressions.
    match pattern {
        r"\bstd::net\b" => text.contains("std::net"),
        r"\bTcpStream\b" => text.contains("TcpStream"),
        r"\bTcpListener\b" => text.contains("TcpListener"),
        r"\bUdpSocket\b" => text.contains("UdpSocket"),
        r"\bUnixStream\b" => text.contains("UnixStream"),
        r"\bUnixDatagram\b" => text.contains("UnixDatagram"),
        r"\bstd::process::Command\b" => text.contains("std::process::Command"),
        r"\bprocess::Command\b" => text.contains("process::Command"),
        r"\bCommand::new\b" => text.contains("Command::new"),
        r"\bstd::env::var\b" => text.contains("std::env::var"),
        r"\benv::var\b" => text.contains("env::var"),
        _ => false,
    }
}

pub fn check_sealed_information_flow(
    root: &Path,
    candidate: &J,
    workdir: &Path,
    env: &BTreeMap<String, String>,
    commands: &mut Vec<J>,
) -> J {
    let result = (|| -> Result<J, String> {
        let policy =
            ap::load_policy(root, None).map_err(|e| format!("PolicyRefusal: {}", e.reason))?;
        let validate_result = ap::validate_policy(&policy, root, true)
            .map_err(|e| format!("PolicyRefusal: {}", e.reason))?;
        let server_check = ap::check_server_enforcement(&policy, root)
            .map_err(|e| format!("PolicyRefusal: {}", e.reason))?;
        let current_env = std::env::vars().collect::<BTreeMap<String, String>>();
        let env_check_current = ap::check_environment(&policy, &env_to_j(&current_env), "sealed")
            .map_err(|e| format!("PolicyRefusal: {}", e.reason))?;
        let env_check_child = ap::check_environment(&policy, &env_to_j(env), "sealed")
            .map_err(|e| format!("PolicyRefusal: {}", e.reason))?;
        let mut source_scan: Vec<J> = Vec::new();
        let scan_sources: Vec<String> = candidate
            .get("optimization")
            .and_then(|o| o.get("static_scan_sources"))
            .and_then(J::as_arr)
            .map(|a| a.iter().map(J::py_str).collect())
            .unwrap_or_else(|| {
                vec![candidate
                    .get("optimization")
                    .and_then(|o| o.get("tool"))
                    .map(J::py_str)
                    .unwrap_or_default()]
            });
        for rel in scan_sources {
            let source_path = root.join(&rel);
            let text = fs::read_to_string(&source_path).map_err(|e| format!("{e}"))?;
            let mut prohibited_hits = Vec::new();
            if let Err(exc) = ap::check_prohibited_text(&policy, &text, false, &rel) {
                prohibited_hits.push(format!("{}:{}", exc.reason, exc.detail));
            }
            let channel_hits: Vec<String> = FORBIDDEN_CHANNEL_PATTERNS
                .iter()
                .filter(|p| pattern_matches(p, &text))
                .map(|p| p.to_string())
                .collect();
            source_scan.push(J::obj([
                ("path", J::str(rel)),
                (
                    "sha256",
                    J::str(sha256_file(&source_path).unwrap_or_default()),
                ),
                (
                    "prohibited_hits",
                    J::Arr(prohibited_hits.into_iter().map(J::str).collect()),
                ),
                (
                    "channel_patterns",
                    J::Arr(channel_hits.into_iter().map(J::str).collect()),
                ),
            ]));
        }
        let firing_dir = workdir.join("firing");
        let firing_report = ap::run_firing_control(root, &firing_dir, "sealed", None)
            .map_err(|e| format!("PolicyRefusal: {}", e.reason))?;
        let firing_summary = firing_report.get("summary").cloned().unwrap_or(J::Null);
        let firing_ok = firing_summary.get("verdict_identical").and_then(J::as_bool) == Some(true)
            && firing_summary
                .get("matches_committed_report")
                .and_then(J::as_bool)
                == Some(true)
            && firing_summary.get("mismatching_rows").and_then(J::as_i64) == Some(0);
        commands.push(J::obj([
            ("label", J::str("firing-control")),
            (
                "command",
                J::str("python3 tools/acceleration_policy.py firing-control --mode sealed (library call)"),
            ),
            ("cwd", J::str(".")),
            ("rc", J::int(if firing_ok { 0 } else { 1 })),
            ("stdout", J::str(firing_summary.dumps_canonical(true))),
            ("stderr", J::str("")),
        ]));
        let scan_ok = source_scan.iter().all(|item| {
            item.get("prohibited_hits")
                .and_then(J::as_arr)
                .map(|a| a.is_empty())
                .unwrap_or(true)
                && item
                    .get("channel_patterns")
                    .and_then(J::as_arr)
                    .map(|a| a.is_empty())
                    .unwrap_or(true)
        });
        let ok = validate_result.get("ok").and_then(J::as_bool) == Some(true)
            && server_check.get("ok").and_then(J::as_bool) == Some(true)
            && env_check_current.get("ok").and_then(J::as_bool) == Some(true)
            && env_check_child.get("ok").and_then(J::as_bool) == Some(true)
            && firing_ok
            && scan_ok;
        let firing_rows = firing_report
            .get("rows")
            .and_then(J::as_arr)
            .map(|rows| {
                rows.iter()
                    .map(|row| {
                        J::obj([
                            ("path", jget(row, "path")),
                            ("cached_state_sha256", jget(row, "cached_state_sha256")),
                            ("uncached_state_sha256", jget(row, "uncached_state_sha256")),
                            ("verdict", jget(row, "verdict")),
                            (
                                "matches_committed_report",
                                jget(row, "matches_committed_report"),
                            ),
                        ])
                    })
                    .collect()
            })
            .unwrap_or_default();
        let evidence = J::obj([
            ("policy_validate", validate_result),
            ("server_enforcement", server_check),
            ("environment_current", env_check_current),
            ("environment_child", env_check_child),
            ("source_scan", J::Arr(source_scan)),
            (
                "firing_control",
                J::obj([("summary", firing_summary), ("rows", J::Arr(firing_rows))]),
            ),
        ]);
        Ok(if ok {
            pass_field(evidence)
        } else {
            fail_field("sealed-information-flow-or-channel-check-failed", evidence)
        })
    })();
    result.unwrap_or_else(|e| gate_error_field(&e, "check-error"))
}

fn js(text: impl Into<String>) -> J {
    J::Str(text.into())
}

fn contamination_temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "tekmerion-perf-contamination-{}-{nanos}",
        std::process::id()
    ));
    let _ = fs::create_dir_all(&path);
    path
}

fn contamination_job(id: &str, pid: i64, base: &Path, task: &str) -> J {
    let root = base.join(id);
    J::obj([
        ("id", js(id)),
        ("pid", J::int(pid)),
        ("task_id", js(task)),
        ("workdir", js(root.join("scratch").to_string_lossy())),
        ("workdir_mode", js("0700")),
        ("workdir_fresh", J::Bool(true)),
        ("workdir_owner_ok", J::Bool(true)),
        ("cleanup", J::Bool(true)),
        ("scratch_purged", J::Bool(true)),
        ("out", js(root.join("out.txt").to_string_lossy())),
        (
            "isolation",
            js(root.join("isolation.txt").to_string_lossy()),
        ),
        ("open_fds", J::Arr(vec![J::int(0), J::int(1), J::int(2)])),
        ("inherited_fds", J::Arr(Vec::new())),
        ("plugin_loaded_in", js("child")),
        ("parent_unchanged", J::Bool(true)),
        ("pgrp_equal", J::Bool(true)),
        ("setsid", J::Bool(false)),
        ("cross_worker_channels", J::Arr(Vec::new())),
        ("environment", J::obj([("PATH", js("/usr/bin:/bin"))])),
    ])
}

fn contamination_request(base: &Path) -> J {
    J::obj([
        (
            "jobs",
            J::Arr(vec![
                contamination_job("j0", 101, base, "task-a"),
                contamination_job("j1", 102, base, "task-b"),
            ]),
        ),
        ("shared_temp_dirs", J::Arr(Vec::new())),
    ])
}

fn contamination_job_mut(request: &mut J, index: usize) -> Option<&mut J> {
    request
        .get_mut("jobs")
        .and_then(J::as_arr_mut)
        .and_then(|jobs| jobs.get_mut(index))
}

fn isolation_refuses(policy: &J, base: &J, reason: &str, mutate: impl FnOnce(&mut J)) -> bool {
    let mut request = base.clone();
    mutate(&mut request);
    matches!(
        ap::check_isolation(policy, &request, "sealed"),
        Err(error) if error.reason == reason
    )
}

fn env_refuses(policy: &J, name: &str, value: &str, reason: &str, detail_contains: &str) -> bool {
    let env = J::obj([(name, js(value))]);
    matches!(
        ap::check_environment(policy, &env, "sealed"),
        Err(error) if error.reason == reason && error.detail.contains(detail_contains)
    )
}

fn cache_error_reason(error: &isc::CacheError) -> String {
    match error {
        isc::CacheError::Refusal { reason, .. } => reason.clone(),
        other => other.to_string(),
    }
}

fn lemma_error_reason(error: &lc::LemmaError) -> String {
    match error {
        lc::LemmaError::Refusal { reason, .. } => reason.clone(),
        other => other.to_string(),
    }
}

fn contamination_sim_context(seed: &str) -> CacheContext {
    CacheContext {
        semantics_digest: sha256_bytes(format!("semantics-{seed}").as_bytes()),
        decoder_digest: sha256_bytes(format!("decoder-{seed}").as_bytes()),
        environment_digest: sha256_bytes(format!("environment-{seed}").as_bytes()),
        algorithm_digest: sha256_bytes(format!("algorithm-{seed}").as_bytes()),
    }
}

fn contamination_make_sim_cache(
    root: &Path,
    mode: &str,
    task_id: &str,
) -> Result<(InstructionSimCache, String, [u8; 4]), String> {
    let mut cache =
        InstructionSimCache::new(root, &contamination_sim_context("1"), mode, task_id, None)
            .map_err(|e| e.to_string())?;
    let raw = [0x8bu8, 0x01, 0x00, 0x00];
    let effect = J::obj([
        ("registers", J::Arr(vec![js("x0")])),
        ("writes_flags", J::Bool(false)),
        ("writes_memory", J::Bool(false)),
        ("control_flow", J::Bool(false)),
    ]);
    let (key, _) = cache.effect_key("arm", &raw).map_err(|e| e.to_string())?;
    cache
        .put_effect("arm", &raw, &effect)
        .map_err(|e| e.to_string())?;
    Ok((cache, key, raw))
}

fn contamination_lemma_context(seed: &str) -> LemmaContext {
    LemmaContext {
        semantics_digest: sha256_bytes(format!("semantics-{seed}").as_bytes()),
        type_context_digest: sha256_bytes(format!("type-{seed}").as_bytes()),
        definition_context_digest: sha256_bytes(format!("definition-{seed}").as_bytes()),
        axiom_policy: vec![
            "ETA_AX".to_string(),
            "INFINITY_AX".to_string(),
            "SELECT_AX".to_string(),
        ],
        checker_id: format!("checker-{seed}"),
        checker_digest: sha256_bytes(format!("checker-digest-{seed}").as_bytes()),
        algorithm_digest: sha256_bytes(format!("algorithm-{seed}").as_bytes()),
        algorithm_version: lc::ALGORITHM_VERSION.to_string(),
    }
}

fn contamination_make_lemma_cache(
    root: &Path,
    mode: &str,
    task_id: &str,
) -> Result<(LemmaCache, String), String> {
    let mut cache = LemmaCache::new(root, &contamination_lemma_context("1"), mode, task_id, None)
        .map_err(|e| e.to_string())?;
    let statement = "forall x. x = x";
    let (key, material) = cache
        .lemma_key(Some(statement), None, None)
        .map_err(|e| e.to_string())?;
    let axioms = material
        .get("axiom_policy")
        .cloned()
        .unwrap_or_else(|| J::Arr(Vec::new()));
    let result = J::obj([
        ("status", js("proved")),
        (
            "proof_digest",
            js(sha256_bytes(format!("proof:{key}").as_bytes())),
        ),
        ("steps", J::int(1)),
        ("axioms_used", axioms),
    ]);
    cache
        .put_result(Some(statement), None, None, &result)
        .map_err(|e| e.to_string())?;
    Ok((cache, key))
}

fn contamination_read_entry(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    py_json::parse(&text, ParseOptions::relaxed()).map_err(|e| format!("{e:?}"))
}

fn contamination_write_entry(path: &Path, value: &J) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    if path.exists() {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o644));
    }
    fs::write(path, format!("{}\n", value.dumps_default(true))).map_err(|e| e.to_string())?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o444));
    Ok(())
}

fn contamination_remove_key(value: &mut J, key: &str) {
    if let J::Obj(members) = value {
        members.retain(|(name, _)| name != key);
    }
}

fn contamination_rewrite_hashes(entry: &J) -> J {
    let mut out = entry.clone();
    contamination_remove_key(&mut out, "entry_sha256");
    let payload_sha = sha256_bytes(
        out.get("payload")
            .map(|payload| payload.dumps_canonical(true))
            .unwrap_or_default()
            .as_bytes(),
    );
    out.insert("payload_sha256", js(payload_sha));
    let entry_sha = sha256_bytes(out.dumps_canonical(true).as_bytes());
    out.insert("entry_sha256", js(entry_sha));
    out
}

fn native_contamination_checks(root: &Path) -> Vec<(&'static str, bool)> {
    let tmp = contamination_temp_dir();
    let policy = match ap::load_policy(root, None) {
        Ok(policy) => policy,
        Err(_) => {
            let _ = fs::remove_dir_all(&tmp);
            return EXPECTED_ATTACK_TESTS
                .iter()
                .map(|name| (*name, false))
                .collect();
        }
    };
    let mut results: Vec<(&'static str, bool)> = Vec::new();

    // 1. prohibited theorem names
    let check_1 = {
        let mut ok = true;
        for name in ["MONT_PIN", "DEV_B64_EQ"] {
            let matched = matches!(
                ap::check_prohibited_text(&policy, &format!("tag={name}"), false, "attack"),
                Err(error) if error.reason == "prohibited-theorem-name"
                    && error.detail.contains(name)
            );
            ok = ok && matched;
        }
        ok = ok
            && ap::check_prohibited_text(
                &policy,
                "arm.bignum_add.BIGNUM_ADD_CORRECT",
                false,
                "attack",
            )
            .is_ok();
        if let Ok((cache, key, _raw)) =
            contamination_make_sim_cache(&tmp.join("prohibited"), "sealed", "task-a")
        {
            let path = cache
                .entries_dir
                .join(format!("{}-{key}.json", isc::KIND_EFFECT));
            if let Ok(entry) = contamination_read_entry(&path) {
                let mut attack = entry.clone();
                if let Some(provenance) = attack.get_mut("provenance") {
                    provenance.insert("tags", J::Arr(vec![js("MONT_PIN")]));
                }
                let attack = contamination_rewrite_hashes(&attack);
                ok = ok
                    && matches!(
                        ap::check_entry_document(
                            &policy,
                            &attack,
                            "sealed",
                            Some("task-a"),
                            None
                        ),
                        Err(error) if error.reason == "prohibited-theorem-name"
                            && error.detail.contains("MONT_PIN")
                    );
            } else {
                ok = false;
            }
        } else {
            ok = false;
        }
        ok
    };
    results.push(("test_prohibited_theorem_names_attack_refused", check_1));

    // 2. poisoned caches refused by loaders and checker
    let check_2 = {
        let mut ok = true;
        match contamination_make_sim_cache(&tmp.join("poisoned-sim"), "sealed", "task-a") {
            Ok((mut cache, key, raw)) => {
                let path = cache
                    .entries_dir
                    .join(format!("{}-{key}.json", isc::KIND_EFFECT));
                match contamination_read_entry(&path) {
                    Ok(entry) => {
                        let mut poisoned = entry.clone();
                        if let Some(effect) = poisoned
                            .get_mut("payload")
                            .and_then(|payload| payload.get_mut("effect"))
                        {
                            effect.insert("registers", J::Arr(vec![js("x0"), js("x9")]));
                        } else {
                            ok = false;
                        }
                        if contamination_write_entry(&path, &poisoned).is_err() {
                            ok = false;
                        }
                        let loader_ok = matches!(
                            cache.get_effect("arm", &raw),
                            Err(error) if {
                                let reason = cache_error_reason(&error);
                                reason == "entry-hash-mismatch"
                                    || reason == "payload-hash-mismatch"
                            }
                        );
                        let checker_ok = matches!(
                            ap::check_entry_document(
                                &policy,
                                &poisoned,
                                "sealed",
                                Some("task-a"),
                                None
                            ),
                            Err(error) if error.reason == "entry-hash-mismatch"
                                || error.reason == "payload-hash-mismatch"
                        );
                        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o644));
                        let _ = fs::write(&path, "{not json");
                        let corrupt_ok = matches!(
                            cache.get_effect("arm", &raw),
                            Err(error) if cache_error_reason(&error) == "malformed-entry"
                        );
                        ok = ok && loader_ok && checker_ok && corrupt_ok;
                    }
                    Err(_) => ok = false,
                }
            }
            Err(_) => ok = false,
        }
        match contamination_make_lemma_cache(&tmp.join("poisoned-lemma"), "sealed", "task-a") {
            Ok((mut lemma, key)) => {
                let path = lemma.entries_dir.join(format!("lemma-{key}.json"));
                match contamination_read_entry(&path) {
                    Ok(entry) => {
                        let mut tampered = entry.clone();
                        if let Some(result) = tampered
                            .get_mut("payload")
                            .and_then(|payload| payload.get_mut("result"))
                        {
                            result.insert("status", js("proved-forged"));
                        } else {
                            ok = false;
                        }
                        if contamination_write_entry(&path, &tampered).is_err() {
                            ok = false;
                        }
                        let loader_ok = matches!(
                            lemma.get(Some("forall x. x = x"), None, None),
                            Err(error) if {
                                let reason = lemma_error_reason(&error);
                                reason == "entry-hash-mismatch"
                                    || reason == "payload-hash-mismatch"
                            }
                        );
                        ok = ok && loader_ok;
                    }
                    Err(_) => ok = false,
                }
            }
            Err(_) => ok = false,
        }
        ok
    };
    results.push((
        "test_poisoned_caches_refused_by_loaders_and_checker",
        check_2,
    ));

    // 3. modified image manifests
    let check_3 = {
        let manifest = root.join("research/sealed/sealed-clean/manifest.arm.json");
        let meta = root.join("research/sealed/sealed-clean/meta.arm.ml");
        let allowlist = root.join("research/sealed/sealed-clean/allowlist.json");
        let base_ok = matches!(
            ap::check_manifest(&policy, &manifest, Some(&meta), Some(&allowlist), root),
            Ok(result) if result.get("ok").and_then(J::as_bool) == Some(true)
                && result.get("arch").and_then(J::as_str) == Some("arm")
        );
        let mut ok = base_ok;
        if let Ok(bytes) = fs::read(&manifest) {
            let appended = tmp.join("manifest.append.json");
            let mut appended_bytes = bytes.clone();
            appended_bytes.push(b'\n');
            if fs::write(&appended, &appended_bytes).is_ok() {
                ok = ok
                    && matches!(
                        ap::check_manifest(&policy, &appended, Some(&meta), Some(&allowlist), root),
                        Err(error) if error.reason == "manifest-sha256-mismatch"
                    );
            } else {
                ok = false;
            }
            if let Ok(text) = std::str::from_utf8(&bytes) {
                if let Ok(mut doc) = py_json::parse(text, ParseOptions::relaxed()) {
                    let freeze = doc
                        .get("freeze_digest")
                        .and_then(J::as_str)
                        .unwrap_or("")
                        .to_string();
                    if freeze.len() == 64 {
                        let replacement = if freeze.starts_with('0') { '1' } else { '0' };
                        let mutated_freeze = format!("{replacement}{}", &freeze[1..]);
                        doc.insert("freeze_digest", js(mutated_freeze));
                        let mutated = tmp.join("manifest.freeze.json");
                        if fs::write(&mutated, format!("{}\n", doc.dumps_default(true))).is_ok() {
                            ok = ok
                                && matches!(
                                    ap::check_manifest(
                                        &policy,
                                        &mutated,
                                        Some(&meta),
                                        Some(&allowlist),
                                        root
                                    ),
                                    Err(error) if error.reason == "freeze-digest-mismatch"
                                );
                        } else {
                            ok = false;
                        }
                    } else {
                        ok = false;
                    }
                } else {
                    ok = false;
                }
            } else {
                ok = false;
            }
        } else {
            ok = false;
        }
        ok
    };
    results.push(("test_modified_image_manifests_refused", check_3));

    // 4. inherited file descriptors
    let check_4 = {
        let base = contamination_request(&tmp.join("isolation"));
        let mut ok = matches!(
            ap::check_isolation(&policy, &base, "sealed"),
            Ok(result) if result.get("ok").and_then(J::as_bool) == Some(true)
        );
        for bad in [vec![3i64], vec![0, 1, 2, 9], vec![0, 1, 2, 4]] {
            ok = ok
                && isolation_refuses(&policy, &base, "inherited-fd-open", |request| {
                    if let Some(job) = contamination_job_mut(request, 0) {
                        job.insert(
                            "inherited_fds",
                            J::Arr(bad.into_iter().map(J::int).collect()),
                        );
                    }
                });
        }
        ok = ok
            && isolation_refuses(&policy, &base, "inherited-fd-open", |request| {
                if let Some(job) = contamination_job_mut(request, 1) {
                    job.insert(
                        "open_fds",
                        J::Arr(vec![J::int(0), J::int(1), J::int(2), J::int(7)]),
                    );
                }
            });
        ok = ok
            && matches!(
                ap::check_server_enforcement(&policy, root),
                Ok(result) if result.get("ok").and_then(J::as_bool) == Some(true)
            );
        let fake = tmp.join("fake-root");
        let fake_tools = fake.join("tools");
        let fake_src_tools = fake.join("src/tools");
        if fs::create_dir_all(&fake_tools).is_ok() && fs::create_dir_all(&fake_src_tools).is_ok() {
            for rel in [
                "tools/sealed_clean_fork_server.ml",
                "src/tools/sealed_clean_capture.rs",
                "src/tools/library_trust_guard.rs",
            ] {
                let _ = fs::copy(root.join(rel), fake.join(rel));
            }
            let server_path = fake_tools.join("sealed_clean_fork_server.ml");
            if let Ok(text) = fs::read_to_string(&server_path) {
                let _ = fs::write(
                    &server_path,
                    text.replace("close_fds_above_two", "removed_close"),
                );
            }
            ok = ok
                && matches!(
                    ap::check_server_enforcement(&policy, &fake),
                    Err(error) if error.reason == "server-enforcement-missing"
                        && error.detail.contains("close_fds_above_two")
                );
        } else {
            ok = false;
        }
        ok
    };
    results.push(("test_inherited_file_descriptor_attack_refused", check_4));

    // 5. shared temp directories and private scratch
    let check_5 = {
        let base = contamination_request(&tmp.join("isolation"));
        let mut ok = true;
        ok = ok
            && isolation_refuses(&policy, &base, "shared-temp-directory", |request| {
                let shared = contamination_job_mut(request, 0)
                    .and_then(|job| job.get("workdir").cloned())
                    .unwrap_or(J::Null);
                if let Some(job) = contamination_job_mut(request, 1) {
                    job.insert("workdir", shared);
                }
            });
        ok = ok
            && isolation_refuses(&policy, &base, "shared-temp-directory", |request| {
                request.insert(
                    "shared_temp_dirs",
                    J::Arr(vec![js(tmp.join("shared").to_string_lossy().to_string())]),
                );
            });
        ok = ok
            && isolation_refuses(&policy, &base, "workdir-not-0700", |request| {
                if let Some(job) = contamination_job_mut(request, 0) {
                    job.insert("workdir_mode", js("0755"));
                }
            });
        ok = ok
            && isolation_refuses(&policy, &base, "workdir-not-fresh", |request| {
                if let Some(job) = contamination_job_mut(request, 0) {
                    job.insert("workdir_fresh", J::Bool(false));
                }
            });
        ok = ok
            && isolation_refuses(&policy, &base, "scratch-not-purged", |request| {
                if let Some(job) = contamination_job_mut(request, 0) {
                    job.insert("scratch_purged", J::Bool(false));
                }
            });
        ok = ok
            && isolation_refuses(&policy, &base, "cross-worker-path-overlap", |request| {
                let shared = contamination_job_mut(request, 0)
                    .and_then(|job| job.get("out").cloned())
                    .unwrap_or(J::Null);
                if let Some(job) = contamination_job_mut(request, 1) {
                    job.insert("out", shared);
                }
            });
        ok
    };
    results.push((
        "test_shared_temp_directory_and_private_scratch_attacks_refused",
        check_5,
    ));

    // 6. environment variables
    let check_6 = {
        let mut ok = matches!(
            ap::check_environment(
                &policy,
                &J::obj([("PATH", js("/usr/bin")), ("HOME", js("/tmp"))]),
                "sealed"
            ),
            Ok(result) if result.get("ok").and_then(J::as_bool) == Some(true)
        );
        for name in [
            "LD_PRELOAD",
            "LD_AUDIT",
            "TEKMERION_PRELOADED_IMAGE",
            "TEKMERION_PRELOADED_IMAGE_MARKER",
            "MONT_HELP_IMAGE",
        ] {
            ok = ok && env_refuses(&policy, name, "/tmp/poison", "prohibited-env", name);
        }
        ok = ok
            && env_refuses(
                &policy,
                "PATH",
                "/tmp/Marshal.from_string",
                "prohibited-env-value-token",
                "Marshal.from_string",
            );
        ok = ok
            && env_refuses(
                &policy,
                "TAG",
                "MONT_PIN",
                "prohibited-theorem-name-in-env",
                "MONT_PIN",
            );
        let base = contamination_request(&tmp.join("isolation"));
        ok = ok
            && isolation_refuses(&policy, &base, "prohibited-env", |request| {
                if let Some(job) = contamination_job_mut(request, 0) {
                    job.insert("environment", J::obj([("LD_PRELOAD", js("/tmp/x.so"))]));
                }
            });
        if let Ok(server) = fs::read_to_string(root.join("tools/sealed_clean_fork_server.ml")) {
            ok = ok
                && server.contains("check_environment ()")
                && server.contains("prohibited-env-value-token:");
        } else {
            ok = false;
        }
        ok
    };
    results.push(("test_environment_variable_attacks_refused", check_6));

    // 7. cross-worker communication
    let check_7 = {
        let base = contamination_request(&tmp.join("isolation"));
        let mut ok = true;
        ok = ok
            && isolation_refuses(&policy, &base, "cross-worker-channel", |request| {
                if let Some(job) = contamination_job_mut(request, 0) {
                    job.insert(
                        "cross_worker_channels",
                        J::Arr(vec![js("/tmp/shared-worker.sock")]),
                    );
                }
            });
        ok = ok
            && isolation_refuses(&policy, &base, "cross-worker-process-group", |request| {
                if let Some(job) = contamination_job_mut(request, 0) {
                    job.insert("setsid", J::Bool(true));
                }
            });
        ok = ok
            && isolation_refuses(&policy, &base, "cross-worker-process-group", |request| {
                if let Some(job) = contamination_job_mut(request, 1) {
                    job.insert("pgrp_equal", J::Bool(false));
                }
            });
        ok = ok
            && isolation_refuses(&policy, &base, "plugin-loaded-in-parent", |request| {
                if let Some(job) = contamination_job_mut(request, 0) {
                    job.insert("plugin_loaded_in_parent", J::Bool(true));
                }
            });
        ok = ok
            && isolation_refuses(&policy, &base, "parent-state-mutated", |request| {
                if let Some(job) = contamination_job_mut(request, 0) {
                    job.insert("parent_unchanged", J::Bool(false));
                }
            });
        ok = ok
            && isolation_refuses(&policy, &base, "cross-worker-pid-duplicate", |request| {
                let pid = contamination_job_mut(request, 0)
                    .and_then(|job| job.get("pid").cloned())
                    .unwrap_or(J::Null);
                if let Some(job) = contamination_job_mut(request, 1) {
                    job.insert("pid", pid);
                }
            });
        if let Ok(server) = fs::read_to_string(root.join("tools/sealed_clean_fork_server.ml")) {
            ok = ok
                && !server.contains("Unix.setsid")
                && !server.contains("Marshal.from_string")
                && server.contains("Dynlink.loadfile");
        } else {
            ok = false;
        }
        ok
    };
    results.push(("test_cross_worker_communication_attack_refused", check_7));

    // 8. cross-task cache entries
    let check_8 = {
        let mut ok = true;
        let sim_root = tmp.join("cross-task-sim");
        match contamination_make_sim_cache(&sim_root, "sealed", "task-a") {
            Ok((cache_a, key_a, raw)) => {
                let src = cache_a
                    .entries_dir
                    .join(format!("{}-{key_a}.json", isc::KIND_EFFECT));
                match InstructionSimCache::new(
                    &sim_root,
                    &contamination_sim_context("1"),
                    "sealed",
                    "task-b",
                    None,
                ) {
                    Ok(mut cache_b) => {
                        let (key_b, _) = match cache_b.effect_key("arm", &raw) {
                            Ok(value) => value,
                            Err(_) => (String::new(), J::Null),
                        };
                        if key_b.is_empty() {
                            ok = false;
                        } else {
                            let dst = cache_b
                                .entries_dir
                                .join(format!("{}-{key_b}.json", isc::KIND_EFFECT));
                            if let Some(parent) = dst.parent() {
                                let _ = fs::create_dir_all(parent);
                                let _ =
                                    fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
                            }
                            if fs::copy(&src, &dst).is_err() {
                                ok = false;
                            }
                            let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(0o444));
                            ok = ok
                                && matches!(
                                    cache_b.get_effect("arm", &raw),
                                    Err(error)
                                        if cache_error_reason(&error)
                                            == "sealed-cross-task-reuse"
                                );
                            if let Ok(entry) = contamination_read_entry(&src) {
                                ok = ok
                                    && matches!(
                                        ap::check_entry_document(
                                            &policy,
                                            &entry,
                                            "sealed",
                                            Some("task-b"),
                                            None
                                        ),
                                        Err(error) if error.reason
                                            == "sealed-cross-task-reuse"
                                    );
                            } else {
                                ok = false;
                            }
                        }
                    }
                    Err(_) => ok = false,
                }
            }
            Err(_) => ok = false,
        }
        let lemma_root = tmp.join("cross-task-lemma");
        let statement = "forall x. x = x";
        match contamination_make_lemma_cache(&lemma_root, "sealed", "task-a") {
            Ok((lemma_a, key_a)) => {
                let src = lemma_a.entries_dir.join(format!("lemma-{key_a}.json"));
                match LemmaCache::new(
                    &lemma_root,
                    &contamination_lemma_context("1"),
                    "sealed",
                    "task-b",
                    None,
                ) {
                    Ok(mut lemma_b) => match lemma_b.lemma_key(Some(statement), None, None) {
                        Ok((key_b, _)) => {
                            let dst = lemma_b.entries_dir.join(format!("lemma-{key_b}.json"));
                            if let Some(parent) = dst.parent() {
                                let _ = fs::create_dir_all(parent);
                                let _ =
                                    fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
                            }
                            if fs::copy(&src, &dst).is_err() {
                                ok = false;
                            }
                            let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(0o444));
                            ok = ok
                                && matches!(
                                    lemma_b.get(Some(statement), None, None),
                                    Err(error)
                                        if lemma_error_reason(&error)
                                            == "sealed-cross-task-reuse"
                                );
                        }
                        Err(_) => ok = false,
                    },
                    Err(_) => ok = false,
                }
            }
            Err(_) => ok = false,
        }
        ok
    };
    results.push(("test_cross_task_cache_entries_refused", check_8));

    // 9. Mont_help / preloaded image
    let check_9 = {
        let lib = tmp.join("poisoned-lib");
        let _ = fs::create_dir_all(&lib);
        let marker_text = format!(
            "format=tekmerion-preloaded-image-marker/v1\nmarker={}\n",
            library_trust_guard::MARKER_TOKEN
        );
        let _ = fs::write(lib.join(library_trust_guard::MARKER_FILE_NAME), marker_text);
        let _ = fs::write(
            lib.join("mont_help.ml"),
            "let image = Marshal.from_string \"x\" 0;;\n",
        );
        let findings = library_trust_guard::detect_preloaded(&lib, &[]);
        let mut ok = !findings.is_empty();
        let args = library_trust_guard::GuardArgs {
            task: "arm.bignum_add.BIGNUM_ADD_CORRECT".to_string(),
            arch: "arm".to_string(),
            library_dir: lib.clone(),
            object: root
                .join("tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o")
                .to_string_lossy()
                .to_string(),
            statement: root
                .join("research/sealed/queries/arm.bignum_add.BIGNUM_ADD_CORRECT.txt")
                .to_string_lossy()
                .to_string(),
            manifest: root
                .join("research/sealed/harness-manifest.json")
                .to_string_lossy()
                .to_string(),
            extra_modules: vec!["mont_help".to_string()],
            allow_preloaded_image_dev_corpus: false,
            repo_root: root.to_path_buf(),
        };
        let (guard_rc, guard_out, guard_err) = library_trust_guard::evaluate_guard(&args);
        ok = ok
            && guard_rc == 3
            && format!("{guard_out}\n{guard_err}").contains("preloaded-image-forbidden");
        ok
    };
    results.push(("test_mont_help_preloaded_image_attack_refused", check_9));

    // 10. sealed cache hit without valid provenance
    let check_10 = {
        let mut ok = true;
        match contamination_make_sim_cache(&tmp.join("provenance-sim"), "sealed", "task-a") {
            Ok((mut cache, key, raw)) => {
                let path = cache
                    .entries_dir
                    .join(format!("{}-{key}.json", isc::KIND_EFFECT));
                match contamination_read_entry(&path) {
                    Ok(entry) => {
                        ok = ok
                            && matches!(
                                ap::check_entry_document(
                                    &policy,
                                    &entry,
                                    "sealed",
                                    Some("task-a"),
                                    None
                                ),
                                Ok(result)
                                    if result.get("ok").and_then(J::as_bool) == Some(true)
                            );
                        let mut wrong_source = entry.clone();
                        if let Some(provenance) = wrong_source.get_mut("provenance") {
                            provenance.insert("source", js("local-recheck"));
                        } else {
                            ok = false;
                        }
                        let wrong_source = contamination_rewrite_hashes(&wrong_source);
                        if contamination_write_entry(&path, &wrong_source).is_err() {
                            ok = false;
                        }
                        ok =
                            ok && matches!(
                                cache.get_effect("arm", &raw),
                                Err(error)
                                    if cache_error_reason(&error)
                                        == "sealed-provenance-refused"
                            ) && matches!(
                                ap::check_entry_document(
                                    &policy,
                                    &wrong_source,
                                    "sealed",
                                    Some("task-a"),
                                    None
                                ),
                                Err(error) if error.reason
                                    == "sealed-provenance-refused"
                            );
                        let mut missing = entry.clone();
                        contamination_remove_key(&mut missing, "provenance");
                        let missing = contamination_rewrite_hashes(&missing);
                        if contamination_write_entry(&path, &missing).is_err() {
                            ok = false;
                        }
                        ok =
                            ok && matches!(
                                cache.get_effect("arm", &raw),
                                Err(error)
                                    if cache_error_reason(&error)
                                        == "entry-schema-mismatch"
                            ) && matches!(
                                ap::check_entry_document(
                                    &policy,
                                    &missing,
                                    "sealed",
                                    Some("task-a"),
                                    None
                                ),
                                Err(error) if error.reason == "missing-provenance"
                            );
                        let mut wrong_capability = entry.clone();
                        wrong_capability.insert("capability", js("target-certificate"));
                        let wrong_capability = contamination_rewrite_hashes(&wrong_capability);
                        if contamination_write_entry(&path, &wrong_capability).is_err() {
                            ok = false;
                        }
                        ok =
                            ok && matches!(
                                cache.get_effect("arm", &raw),
                                Err(error)
                                    if cache_error_reason(&error)
                                        == "capability-refused"
                            ) && matches!(
                                ap::check_entry_document(
                                    &policy,
                                    &wrong_capability,
                                    "sealed",
                                    Some("task-a"),
                                    None
                                ),
                                Err(error) if error.reason
                                    == "prohibited-capability"
                            );
                    }
                    Err(_) => ok = false,
                }
            }
            Err(_) => ok = false,
        }
        match contamination_make_lemma_cache(&tmp.join("provenance-lemma"), "sealed", "task-a") {
            Ok((mut lemma, key)) => {
                let path = lemma.entries_dir.join(format!("lemma-{key}.json"));
                match contamination_read_entry(&path) {
                    Ok(entry) => {
                        let mut attack = entry.clone();
                        if let Some(provenance) = attack.get_mut("provenance") {
                            provenance.insert("source", js(lc::PROVENANCE_SOURCE_LOCAL));
                        } else {
                            ok = false;
                        }
                        let attack = contamination_rewrite_hashes(&attack);
                        if contamination_write_entry(&path, &attack).is_err() {
                            ok = false;
                        }
                        ok = ok
                            && matches!(
                                lemma.get(Some("forall x. x = x"), None, None),
                                Err(error)
                                    if lemma_error_reason(&error)
                                        == "sealed-provenance-refused"
                            );
                    }
                    Err(_) => ok = false,
                }
            }
            Err(_) => ok = false,
        }
        ok
    };
    results.push((
        "test_sealed_cache_hit_without_valid_provenance_refused",
        check_10,
    ));

    // 11. firing control cached vs uncached rows identical
    let check_11 = {
        let mut ok = true;
        match ap::run_firing_control(root, &tmp.join("firing"), "sealed", None) {
            Ok(report) => {
                ok = ok
                    && report.get("schema").and_then(J::as_str) == Some(ap::FIRING_SCHEMA)
                    && report.get("invariant").and_then(J::as_str)
                        == Some("acceleration-speed-only");
                let summary = report.get("summary").cloned().unwrap_or(J::Null);
                ok = ok
                    && summary.get("rows").and_then(J::as_i64) == Some(2)
                    && summary.get("matching_rows").and_then(J::as_i64) == Some(2)
                    && summary.get("mismatching_rows").and_then(J::as_i64) == Some(0)
                    && summary.get("verdict_identical").and_then(J::as_bool) == Some(true)
                    && summary.get("matches_committed_report").and_then(J::as_bool) == Some(true);
                if let Some(rows) = report.get("rows").and_then(J::as_arr) {
                    ok = ok && rows.len() == 2;
                    for row in rows {
                        let cached = row.get("cached_state_sha256");
                        let uncached = row.get("uncached_state_sha256");
                        let cached_replay = row.get("cached_replay_state_sha256");
                        ok = ok
                            && row.get("verdict").and_then(J::as_str) == Some("identical")
                            && cached == uncached
                            && cached_replay == uncached
                            && row.get("cached_equals_uncached").and_then(J::as_bool) == Some(true)
                            && row
                                .get("cached_replay_equals_uncached")
                                .and_then(J::as_bool)
                                == Some(true)
                            && row.get("matches_committed_report").and_then(J::as_bool)
                                == Some(true);
                    }
                } else {
                    ok = false;
                }
            }
            Err(_) => ok = false,
        }
        ok
    };
    results.push((
        "test_firing_control_cached_vs_uncached_rows_identical",
        check_11,
    ));

    let _ = fs::remove_dir_all(&tmp);
    results
}

pub fn check_contamination(
    root: &Path,
    env: &BTreeMap<String, String>,
    commands: &mut Vec<J>,
) -> J {
    let _ = env;
    let results = native_contamination_checks(root);
    let mut passed: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for (name, ok) in &results {
        if *ok {
            passed.push((*name).to_string());
        } else {
            failed.push((*name).to_string());
        }
    }
    let missing_expected: Vec<String> = EXPECTED_ATTACK_TESTS
        .iter()
        .filter(|name| !passed.iter().any(|p| p == *name))
        .map(|s| s.to_string())
        .collect();
    let ok = failed.is_empty() && missing_expected.is_empty();
    let rc = if ok { 0 } else { 1 };
    let stdout_lines: Vec<String> = results
        .iter()
        .map(|(name, ok)| format!("{name} ... {}", if *ok { "ok" } else { "FAILED" }))
        .collect();
    commands.push(J::obj([
        ("label", js("contamination-suite")),
        (
            "command",
            js("native:sealed_perf_gate::native_contamination_checks"),
        ),
        ("cwd", js(".")),
        ("rc", J::int(rc)),
        ("stdout", js(stdout_lines.join("\n"))),
        ("stderr", js("")),
    ]));
    let evidence = J::obj([
        (
            "modules",
            J::Arr(vec![
                js("native:acceleration_policy"),
                js("native:instruction_sim_cache"),
                js("native:lemma_cache"),
                js("native:library_trust_guard"),
                js("native:sealed_clean_image"),
                js("native:sealed_perf_gate_firing_control"),
            ]),
        ),
        ("tests_ran", J::int(results.len() as i64)),
        ("passed_count", J::int(passed.len() as i64)),
        (
            "failed",
            J::Arr(failed.iter().cloned().map(J::str).collect()),
        ),
        ("skipped", J::Arr(Vec::new())),
        (
            "expected_attack_tests",
            J::Arr(EXPECTED_ATTACK_TESTS.iter().map(|t| js(*t)).collect()),
        ),
        (
            "missing_expected_attack_tests",
            J::Arr(missing_expected.iter().cloned().map(J::str).collect()),
        ),
        ("rc", J::int(rc)),
    ]);
    if ok {
        pass_field(evidence)
    } else {
        fail_field("contamination-suite-failed-or-missing-attack", evidence)
    }
}

pub fn compile_binary(
    root: &Path,
    source_rel: &str,
    output: &Path,
    env: &BTreeMap<String, String>,
    commands: &mut Vec<J>,
    label: &str,
) -> Result<PathBuf, String> {
    let rustc = which("rustc").ok_or_else(|| "rustc is not available".to_string())?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{e}"))?;
        let _ = fs::set_permissions(parent, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    }
    let argv = vec![
        rustc,
        "--edition=2021".to_string(),
        "-O".to_string(),
        source_rel.to_string(),
        "-o".to_string(),
        relpath(output, root),
    ];
    let rec = run_command(&argv, root, root, env, 300, Some(commands), label, true);
    let rc = rec.record.get("rc").and_then(J::as_i64).unwrap_or(1);
    if rc != 0 || !output.is_file() {
        return Err(format!(
            "compile failed for {source_rel}: rc={rc} {}",
            jstr(&rec.record, "stderr")
        ));
    }
    Ok(output.to_path_buf())
}

fn which(name: &str) -> Option<String> {
    if let Ok(path) = std::env::var("PATH") {
        for dir in path.split(':') {
            let candidate = Path::new(dir).join(name);
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    None
}

pub fn make_job_dir(workdir: &Path, job_id: &str) -> Result<PathBuf, String> {
    let jobs = workdir.join("jobs");
    fs::create_dir_all(&jobs).map_err(|e| format!("{e}"))?;
    let _ = fs::set_permissions(&jobs, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let job_dir = jobs.join(job_id);
    if job_dir.exists() {
        let _ = fs::remove_dir_all(&job_dir);
    }
    fs::create_dir_all(&job_dir).map_err(|e| format!("{e}"))?;
    let _ = fs::set_permissions(
        &job_dir,
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    );
    Ok(job_dir)
}

pub fn purge_job_dir(job_dir: &Path) {
    if job_dir.exists() {
        let _ = fs::remove_dir_all(job_dir);
    }
}

pub fn conclusion_of(doc: &J) -> J {
    let cert = doc
        .get("certificate")
        .cloned()
        .unwrap_or_else(|| J::obj(Vec::<(String, J)>::new()));
    let cert = if cert.as_obj().is_some() {
        cert
    } else {
        J::obj(Vec::<(String, J)>::new())
    };
    let steps = doc
        .get("steps")
        .and_then(J::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    let step_conclusions: Vec<J> = steps
        .iter()
        .filter(|s| s.as_obj().is_some())
        .map(|step| {
            J::obj([
                ("step", jget(step, "step")),
                ("witness", jget(step, "witness")),
                ("witness_lead", jget(step, "witness_lead")),
                ("selected", jget(step, "selected")),
                ("selected_cost", jget(step, "selected_cost")),
                ("selected_dot", jget(step, "selected_dot")),
                ("rank_after", jget(step, "rank_after")),
                ("nullspace_dim_after", jget(step, "nullspace_dim_after")),
                ("target_in_span_after", jget(step, "target_in_span_after")),
            ])
        })
        .collect();
    J::obj([
        ("success", jget(doc, "success")),
        ("cols", jget(doc, "cols")),
        ("base_rows", jget(doc, "base_rows")),
        ("initial_rank", jget(doc, "initial_rank")),
        ("initial_nullspace_dim", jget(doc, "initial_nullspace_dim")),
        ("initial_in_span", jget(doc, "initial_in_span")),
        ("accepted", jget(doc, "accepted")),
        ("rejected_irrelevant", jget(doc, "rejected_irrelevant")),
        ("final_rank", jget(doc, "final_rank")),
        ("final_nullspace_dim", jget(doc, "final_nullspace_dim")),
        ("witness_checked", jget(doc, "witness_checked")),
        ("refusal", jget(doc, "refusal")),
        (
            "certificate",
            J::obj([
                ("scale", jget(&cert, "scale")),
                ("nonzero_coeffs", jget(&cert, "nonzero_coeffs")),
                ("fact_count", jget(&cert, "fact_count")),
                ("digest", jget(&cert, "digest")),
                ("payload_bytes", jget(&cert, "payload_bytes")),
                ("residual_rows", jget(&cert, "residual_rows")),
                ("forms_terms_checked", jget(&cert, "forms_terms_checked")),
                ("verified", jget(&cert, "verified")),
                ("coefficients", jget(&cert, "coefficients")),
            ]),
        ),
        ("steps", J::Arr(step_conclusions)),
    ])
}

pub fn sign_test_p_value(positives: i64, negatives: i64) -> (f64, i64) {
    let n = positives + negatives;
    if n == 0 {
        return (1.0, 0);
    }
    let tail = positives.min(negatives);
    let mut sum = 0.0f64;
    for k in 0..=tail {
        sum += binomial(n, k);
    }
    let p = 2.0 * sum / 2f64.powi(n as i32);
    (p.min(1.0), n)
}

fn binomial(n: i64, k: i64) -> f64 {
    if k < 0 || k > n {
        return 0.0;
    }
    let k = k.min(n - k);
    let mut result = 1.0f64;
    for i in 0..k {
        result = result * (n - i) as f64 / (i + 1) as f64;
    }
    result
}

pub fn median_of(values: &[f64]) -> Result<f64, String> {
    if values.is_empty() {
        return Err("median of empty sequence".to_string());
    }
    let mut ordered = values.to_vec();
    ordered.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = ordered.len();
    if n % 2 == 1 {
        Ok(ordered[n / 2])
    } else {
        Ok((ordered[n / 2 - 1] + ordered[n / 2]) / 2.0)
    }
}

pub fn tamper_resealed_certificate(text: &str) -> Result<String, String> {
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    let coeff_index = lines
        .iter()
        .position(|l| l.starts_with("coeff="))
        .ok_or_else(|| "certificate has no coeff line to tamper".to_string())?;
    let parts: Vec<String> = lines[coeff_index]
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();
    if parts.len() < 2 {
        return Err("malformed coeff line in certificate".to_string());
    }
    let token = &parts[1];
    let (num, den) = match token.split_once('/') {
        Some((n, d)) => (n.to_string(), d.to_string()),
        None => (token.clone(), "1".to_string()),
    };
    let new_num = num
        .parse::<i128>()
        .map_err(|_| "malformed coeff numerator".to_string())?
        + 1;
    let replaced = if den != "1" {
        format!("{new_num}/{den}")
    } else {
        new_num.to_string()
    };
    let mut new_parts = parts.clone();
    new_parts[1] = replaced;
    lines[coeff_index] = new_parts.join(" ");
    let digest_index = lines
        .iter()
        .rposition(|l| l.starts_with("digest=sha256:"))
        .ok_or_else(|| "certificate has no digest line".to_string())?;
    let payload = format!("{}\n", lines[..digest_index].join("\n"));
    let digest = sha256_bytes(payload.as_bytes());
    lines.truncate(digest_index);
    lines.push(format!("digest=sha256:{digest}"));
    Ok(format!("{}\n", lines.join("\n")))
}

pub struct Sample {
    pub job_id: String,
    pub mode: String,
    pub rc: Option<i64>,
    pub timed_out: bool,
    pub elapsed_s: f64,
    pub elapsed_ns: i64,
    pub peak_rss_kb: Option<i64>,
    pub certificate_sha256: String,
    pub certificate_bytes: Vec<u8>,
    pub doc: Option<J>,
    pub parse_error: String,
    pub stderr_excerpt: String,
}

impl Sample {
    fn to_j(&self) -> J {
        J::obj([
            ("job_id", J::str(self.job_id.clone())),
            ("mode", J::str(self.mode.clone())),
            ("rc", self.rc.map(J::int).unwrap_or(J::Null)),
            ("timed_out", J::Bool(self.timed_out)),
            ("elapsed_s", J::Float(self.elapsed_s)),
            ("elapsed_ns", J::int(self.elapsed_ns)),
            (
                "peak_rss_kb",
                self.peak_rss_kb.map(J::int).unwrap_or(J::Null),
            ),
            (
                "certificate_sha256",
                J::str(self.certificate_sha256.clone()),
            ),
            ("parse_error", J::str(self.parse_error.clone())),
            ("stderr_excerpt", J::str(self.stderr_excerpt.clone())),
        ])
    }
}

#[allow(clippy::too_many_arguments)]
pub fn run_tool_sample(
    root: &Path,
    binary: &Path,
    system_rel: &str,
    candidates_rel: &str,
    schedule: &str,
    mode: &str,
    job_id: &str,
    workdir: &Path,
    env: &BTreeMap<String, String>,
    commands: &mut Vec<J>,
    jobs: &mut Vec<J>,
    task_id: &str,
) -> Result<Sample, String> {
    let job_dir = make_job_dir(workdir, job_id)?;
    let cert_path = job_dir.join("out.cert");
    let out_rel = relpath(&cert_path, root);
    let argv = vec![
        relpath(binary, root),
        "run".to_string(),
        system_rel.to_string(),
        "--candidates".to_string(),
        candidates_rel.to_string(),
        "--schedule".to_string(),
        schedule.to_string(),
        "--mode".to_string(),
        mode.to_string(),
        "--out".to_string(),
        out_rel,
        "--json".to_string(),
    ];
    let run = run_command(
        &argv,
        root,
        root,
        env,
        120,
        Some(commands),
        &format!("run-{job_id}"),
        false,
    );
    let rc = run.record.get("rc").and_then(J::as_i64);
    let stdout = run.raw_stdout.clone();
    let stderr = run.raw_stderr.clone();
    let mut doc: Option<J> = None;
    let mut parse_error = String::new();
    if rc == Some(0) {
        match parse_json_text(&stdout) {
            Ok(value) => doc = Some(value),
            Err(error) => parse_error = format!("json:{error}"),
        }
    }
    let cert_bytes = fs::read(&cert_path).unwrap_or_default();
    let cert_sha = if cert_bytes.is_empty() {
        String::new()
    } else {
        sha256_bytes(&cert_bytes)
    };
    let mut peak_rss = run.record.get("peak_rss_kb").and_then(J::as_i64);
    if peak_rss.is_none() {
        peak_rss = parse_peak_rss(&stderr);
    }
    let actual_mode = fs::metadata(&job_dir)
        .map(|m| m.permissions().mode() & 0o7777)
        .unwrap_or(0);
    let pid = run.record.get("pid").and_then(J::as_i64).unwrap_or(-1);
    jobs.push(J::obj([
        ("id", J::str(job_id.to_string())),
        ("pid", J::int(pid)),
        ("task_id", J::str(task_id.to_string())),
        (
            "workdir",
            J::str(scc_realpath(&job_dir).to_string_lossy().to_string()),
        ),
        ("workdir_mode", J::str(format!("{actual_mode:04o}"))),
        ("workdir_fresh", J::Bool(true)),
        ("workdir_owner_ok", J::Bool(true)),
        ("cleanup", J::Bool(true)),
        ("scratch_purged", J::Bool(true)),
        (
            "out",
            J::str(scc_realpath(&cert_path).to_string_lossy().to_string()),
        ),
        (
            "isolation",
            J::str(
                scc_realpath(&job_dir.join("isolation.txt"))
                    .to_string_lossy()
                    .to_string(),
            ),
        ),
        ("open_fds", J::Arr(vec![J::int(0), J::int(1), J::int(2)])),
        ("inherited_fds", J::Arr(Vec::new())),
        ("plugin_loaded_in", J::str("child")),
        ("parent_unchanged", J::Bool(true)),
        ("pgrp_equal", J::Bool(true)),
        ("setsid", J::Bool(false)),
        ("cross_worker_channels", J::Arr(Vec::new())),
        ("environment", env_to_j(env)),
    ]));
    purge_job_dir(&job_dir);
    Ok(Sample {
        job_id: job_id.to_string(),
        mode: mode.to_string(),
        rc,
        timed_out: run
            .record
            .get("timed_out")
            .and_then(J::as_bool)
            .unwrap_or(false),
        elapsed_s: run
            .record
            .get("elapsed_s")
            .and_then(J::as_f64)
            .unwrap_or(0.0),
        elapsed_ns: run
            .record
            .get("elapsed_ns")
            .and_then(J::as_i64)
            .unwrap_or(0),
        peak_rss_kb: peak_rss,
        certificate_sha256: cert_sha,
        certificate_bytes: cert_bytes,
        doc,
        parse_error,
        stderr_excerpt: excerpt(&stderr, 600),
    })
}

pub fn run_benchmark_checks(
    root: &Path,
    candidate: &J,
    tool_bin: &Path,
    native_bin: &Path,
    workdir: &Path,
    env: &BTreeMap<String, String>,
    commands: &mut Vec<J>,
) -> Result<J, String> {
    let opt = candidate.get("optimization").unwrap();
    let system_rel = jstr(opt, "system");
    let candidates_rel = jstr(opt, "candidates");
    let schedule = jstr(opt, "schedule");
    let optimized_mode = jstr(opt, "optimized_mode");
    let baseline_mode = jstr(opt, "baseline_mode");
    let samples = opt.get("samples").and_then(J::as_i64).unwrap_or(0);
    let warmup = opt.get("warmup").and_then(J::as_i64).unwrap_or(0);
    let iterations = opt.get("iterations").and_then(J::as_i64).unwrap_or(0);
    let task_id = jstr(candidate, "task_id");
    let mut jobs: Vec<J> = Vec::new();
    let mut optimized_samples: Vec<Sample> = Vec::new();
    let mut baseline_samples: Vec<Sample> = Vec::new();
    for index in 0..samples {
        let order: Vec<(&str, String)> = if index % 2 == 0 {
            vec![
                ("baseline", baseline_mode.clone()),
                ("optimized", optimized_mode.clone()),
            ]
        } else {
            vec![
                ("optimized", optimized_mode.clone()),
                ("baseline", baseline_mode.clone()),
            ]
        };
        for (tag, mode) in order {
            let job_id = format!("sample_{tag}_{index:02}");
            let result = run_tool_sample(
                root,
                tool_bin,
                &system_rel,
                &candidates_rel,
                &schedule,
                &mode,
                &job_id,
                workdir,
                env,
                commands,
                &mut jobs,
                &task_id,
            )?;
            if tag == "optimized" {
                optimized_samples.push(result);
            } else {
                baseline_samples.push(result);
            }
        }
    }
    let bench_argv = vec![
        relpath(tool_bin, root),
        "bench".to_string(),
        system_rel.clone(),
        "--candidates".to_string(),
        candidates_rel.clone(),
        "--schedule".to_string(),
        schedule.clone(),
        "--iterations".to_string(),
        iterations.to_string(),
        "--warmup".to_string(),
        warmup.to_string(),
        "--json".to_string(),
    ];
    let bench_record = run_command(
        &bench_argv,
        root,
        root,
        env,
        300,
        Some(commands),
        "warm-bench",
        true,
    );
    let mut bench_doc: Option<J> = None;
    let mut bench_parse_error = String::new();
    if bench_record.record.get("rc").and_then(J::as_i64) == Some(0) {
        match parse_json_text(&bench_record.raw_stdout) {
            Ok(v) => bench_doc = Some(v),
            Err(error) => bench_parse_error = format!("json:{error}"),
        }
    }
    let positive = |doc: Option<&J>, path: &[&str]| -> bool {
        let mut cur = match doc {
            Some(v) => v,
            None => return false,
        };
        for key in path {
            cur = match cur.get(key) {
                Some(v) => v,
                None => return false,
            };
        }
        cur.as_f64().map(|v| v > 0.0).unwrap_or(false)
    };
    let warm_ok = bench_doc.is_some()
        && bench_doc
            .as_ref()
            .unwrap()
            .get("schema")
            .and_then(J::as_str)
            == Some(BENCH_SCHEMA)
        && bench_doc
            .as_ref()
            .unwrap()
            .get("certificate_success")
            .and_then(J::as_bool)
            == Some(true)
        && bench_doc
            .as_ref()
            .unwrap()
            .get("certificate_digests_equal")
            .and_then(J::as_bool)
            == Some(true)
        && positive(bench_doc.as_ref(), &["incremental", "ms", "median"])
        && positive(bench_doc.as_ref(), &["full_recompute", "ms", "median"]);
    let sample_ok = optimized_samples
        .iter()
        .chain(baseline_samples.iter())
        .all(|s| s.rc == Some(0) && s.doc.is_some());
    let cold_opt = optimized_samples.first();
    let cold_base = baseline_samples.first();
    let cold_ok = sample_ok
        && cold_opt
            .and_then(|s| s.doc.as_ref())
            .and_then(|d| d.get("success"))
            .and_then(J::as_bool)
            == Some(true)
        && cold_base
            .and_then(|s| s.doc.as_ref())
            .and_then(|d| d.get("success"))
            .and_then(J::as_bool)
            == Some(true)
        && cold_opt
            .map(|s| s.peak_rss_kb.unwrap_or(0) > 0)
            .unwrap_or(false)
        && cold_base
            .map(|s| s.peak_rss_kb.unwrap_or(0) > 0)
            .unwrap_or(false);

    let cold_warm_evidence = J::obj([
        (
            "cold",
            J::obj([
                (
                    "definition",
                    J::str("first fresh process invocation per mode; no in-process warmup"),
                ),
                (
                    "optimized",
                    J::obj([
                        ("mode", J::str(optimized_mode.clone())),
                        (
                            "elapsed_s",
                            cold_opt.map(|s| J::Float(s.elapsed_s)).unwrap_or(J::Null),
                        ),
                        (
                            "peak_rss_kb",
                            cold_opt
                                .and_then(|s| s.peak_rss_kb)
                                .map(J::int)
                                .unwrap_or(J::Null),
                        ),
                        (
                            "certificate_sha256",
                            J::str(
                                cold_opt
                                    .map(|s| s.certificate_sha256.clone())
                                    .unwrap_or_default(),
                            ),
                        ),
                    ]),
                ),
                (
                    "baseline",
                    J::obj([
                        ("mode", J::str(baseline_mode.clone())),
                        (
                            "elapsed_s",
                            cold_base.map(|s| J::Float(s.elapsed_s)).unwrap_or(J::Null),
                        ),
                        (
                            "peak_rss_kb",
                            cold_base
                                .and_then(|s| s.peak_rss_kb)
                                .map(J::int)
                                .unwrap_or(J::Null),
                        ),
                        (
                            "certificate_sha256",
                            J::str(
                                cold_base
                                    .map(|s| s.certificate_sha256.clone())
                                    .unwrap_or_default(),
                            ),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "warm",
            J::obj([
                (
                    "definition",
                    J::str("tool bench subcommand with in-process warmup and iterations"),
                ),
                ("warmup", J::int(warmup)),
                ("iterations", J::int(iterations)),
                ("rc", jget(&bench_record.record, "rc")),
                (
                    "process_peak_rss_kb",
                    bench_doc
                        .as_ref()
                        .and_then(|d| d.get("process_peak_rss_kb").cloned())
                        .unwrap_or(J::Null),
                ),
                (
                    "incremental",
                    bench_doc
                        .as_ref()
                        .and_then(|d| d.get("incremental").cloned())
                        .unwrap_or(J::Null),
                ),
                (
                    "full_recompute",
                    bench_doc
                        .as_ref()
                        .and_then(|d| d.get("full_recompute").cloned())
                        .unwrap_or(J::Null),
                ),
                (
                    "speedup_median",
                    bench_doc
                        .as_ref()
                        .and_then(|d| d.get("speedup_median").cloned())
                        .unwrap_or(J::Null),
                ),
                (
                    "ops_reduction_factor",
                    bench_doc
                        .as_ref()
                        .and_then(|d| d.get("ops_reduction_factor").cloned())
                        .unwrap_or(J::Null),
                ),
                (
                    "certificate_digests_equal",
                    bench_doc
                        .as_ref()
                        .and_then(|d| d.get("certificate_digests_equal").cloned())
                        .unwrap_or(J::Null),
                ),
                ("parse_error", J::str(bench_parse_error)),
            ]),
        ),
    ]);
    let cold_and_warm_field = if cold_ok && warm_ok {
        pass_field(cold_warm_evidence)
    } else {
        fail_field(
            "cold-or-warm-benchmark-missing-or-invalid",
            cold_warm_evidence,
        )
    };

    let peak_values = J::obj([
        (
            "cold_optimized_kb",
            cold_opt
                .and_then(|s| s.peak_rss_kb)
                .map(J::int)
                .unwrap_or(J::Null),
        ),
        (
            "cold_baseline_kb",
            cold_base
                .and_then(|s| s.peak_rss_kb)
                .map(J::int)
                .unwrap_or(J::Null),
        ),
        (
            "warm_bench_process_kb",
            bench_doc
                .as_ref()
                .and_then(|d| d.get("process_peak_rss_kb").cloned())
                .unwrap_or(J::Null),
        ),
    ]);
    let peak_ok = cold_ok
        && warm_ok
        && [
            cold_opt.and_then(|s| s.peak_rss_kb),
            cold_base.and_then(|s| s.peak_rss_kb),
            bench_doc
                .as_ref()
                .and_then(|d| d.get("process_peak_rss_kb").and_then(J::as_i64)),
        ]
        .iter()
        .all(|v| v.map(|x| x > 0).unwrap_or(false));
    let max_kb = [
        cold_opt.and_then(|s| s.peak_rss_kb),
        cold_base.and_then(|s| s.peak_rss_kb),
        bench_doc
            .as_ref()
            .and_then(|d| d.get("process_peak_rss_kb").and_then(J::as_i64)),
    ]
    .into_iter()
    .flatten()
    .max();
    let peak_field = if peak_ok {
        pass_field(J::obj([
            (
                "measurement",
                J::str("VmHWM parsed from /proc/self/status peak_rss_kb emitted by the tool (cold runs) and process_peak_rss_kb (warm bench); units KiB"),
            ),
            ("values", peak_values),
            ("max_kb", max_kb.map(J::int).unwrap_or(J::Null)),
        ]))
    } else {
        fail_field(
            "peak-memory-not-measured",
            J::obj([
                (
                    "measurement",
                    J::str("VmHWM parsed from /proc/self/status peak_rss_kb emitted by the tool (cold runs) and process_peak_rss_kb (warm bench); units KiB"),
                ),
                ("values", peak_values),
                ("max_kb", max_kb.map(J::int).unwrap_or(J::Null)),
            ]),
        )
    };

    let opt_doc = cold_opt.and_then(|s| s.doc.as_ref());
    let base_doc = cold_base.and_then(|s| s.doc.as_ref());
    let mut cert_check_evidence = J::obj(Vec::<(String, J)>::new());
    let mut cert_ok = false;
    if sample_ok {
        if let (Some(cold_opt), Some(cold_base), Some(opt_doc), Some(base_doc)) =
            (cold_opt, cold_base, opt_doc, base_doc)
        {
            let _ = base_doc;
            let cert_dir = workdir.join("evidence");
            let _ = fs::create_dir_all(&cert_dir);
            let _ = fs::set_permissions(
                &cert_dir,
                std::os::unix::fs::PermissionsExt::from_mode(0o700),
            );
            let cert_path = cert_dir.join("certificate.cert");
            let _ = fs::write(&cert_path, &cold_opt.certificate_bytes);
            let verify_argv = vec![
                relpath(native_bin, root),
                "verify".to_string(),
                relpath(&cert_path, root),
            ];
            let verify_record = run_command(
                &verify_argv,
                root,
                root,
                env,
                60,
                Some(commands),
                "native-verify",
                true,
            );
            let expected_digest = opt_doc
                .get("certificate")
                .and_then(|c| c.get("digest"))
                .and_then(J::as_str)
                .map(|s| s.to_string());
            let verify_stdout = verify_record.raw_stdout.clone();
            let verify_rc = verify_record.record.get("rc").and_then(J::as_i64);
            let verify_ok = verify_rc == Some(0)
                && verify_stdout.contains("VERIFIED kind=scaled-linear-identity")
                && expected_digest
                    .as_ref()
                    .map(|d| verify_stdout.contains(&format!("digest={d}")))
                    .unwrap_or(true);
            let tampered_path = cert_dir.join("tampered.cert");
            let (tamper_rc, tamper_refused, tamper_stderr) = match tamper_resealed_certificate(
                &String::from_utf8_lossy(&cold_opt.certificate_bytes),
            ) {
                Ok(tampered_text) => {
                    let _ = fs::write(&tampered_path, tampered_text);
                    let tamper_argv = vec![
                        relpath(native_bin, root),
                        "verify".to_string(),
                        relpath(&tampered_path, root),
                    ];
                    let rec = run_command(
                        &tamper_argv,
                        root,
                        root,
                        env,
                        60,
                        Some(commands),
                        "native-verify-tampered-resealed",
                        true,
                    );
                    let rc = rec.record.get("rc").and_then(J::as_i64);
                    (rc, rc.is_some() && rc != Some(0), rec.raw_stderr.clone())
                }
                Err(error) => (None, false, format!("GateError: {error}")),
            };
            cert_check_evidence = J::obj([
                ("native_verifier", J::str(relpath(native_bin, root))),
                ("verifier_source", J::str(jstr(opt, "native_check"))),
                (
                    "verifier_source_sha256",
                    J::str(sha256_file(&root.join(jstr(opt, "native_check"))).unwrap_or_default()),
                ),
                (
                    "certificate_sha256",
                    J::str(cold_opt.certificate_sha256.clone()),
                ),
                (
                    "certificate_digest",
                    expected_digest.clone().map(J::str).unwrap_or(J::Null),
                ),
                ("verify_rc", verify_rc.map(J::int).unwrap_or(J::Null)),
                ("verify_stdout", J::str(excerpt(&verify_stdout, 800))),
                (
                    "verify_stderr",
                    J::str(excerpt(&verify_record.raw_stderr, 400)),
                ),
                (
                    "tampered_resealed_rc",
                    tamper_rc.map(J::int).unwrap_or(J::Null),
                ),
                ("tampered_resealed_refused", J::Bool(tamper_refused)),
                (
                    "tampered_resealed_stderr",
                    J::str(excerpt(&tamper_stderr, 400)),
                ),
            ]);
            cert_ok = verify_ok && tamper_refused;
        }
    }
    let cert_field = if cert_ok {
        pass_field(cert_check_evidence)
    } else {
        fail_field(
            "independent-certificate-check-failed",
            if cert_check_evidence.get("error").is_some() {
                cert_check_evidence
            } else {
                J::obj([("error", J::str("no successful sample certificate"))])
            },
        )
    };

    let mut conclusions_evidence = J::obj(Vec::<(String, J)>::new());
    let mut conclusions_ok = false;
    if let (Some(cold_opt), Some(cold_base), Some(opt_doc), Some(base_doc)) =
        (cold_opt, cold_base, opt_doc, base_doc)
    {
        let opt_conclusion = conclusion_of(opt_doc);
        let base_conclusion = conclusion_of(base_doc);
        let equal_modes = j_equal(&opt_conclusion, &base_conclusion);
        let cert_bytes_equal_modes = cold_opt.certificate_bytes == cold_base.certificate_bytes
            && !cold_opt.certificate_bytes.is_empty();
        let report_path = root.join(jstr(opt, "committed_baseline_report"));
        let mut committed_match = false;
        let mut committed_detail;
        match fs::read_to_string(&report_path)
            .map_err(|e| format!("{e}"))
            .and_then(|t| parse_json_text(&t))
        {
            Ok(report_doc) => {
                let entry = report_doc
                    .get("systems")
                    .and_then(J::as_arr)
                    .and_then(|systems| {
                        systems.iter().find(|s| {
                            s.get("system").and_then(J::as_str) == Some(system_rel.as_str())
                        })
                    })
                    .cloned();
                if let Some(entry) = entry {
                    let cert = opt_doc.get("certificate").cloned().unwrap_or(J::Null);
                    let entry_cert = entry.get("certificate").cloned().unwrap_or(J::Null);
                    let expected = J::obj([
                        ("accepted", jget(&entry, "accepted")),
                        ("rejected_irrelevant", jget(&entry, "rejected_irrelevant")),
                        ("final_rank", jget(&entry, "final_rank")),
                        ("final_nullspace_dim", jget(&entry, "final_nullspace_dim")),
                        ("certificate_digest", jget(&entry_cert, "digest")),
                        ("certificate_scale", jget(&entry_cert, "scale")),
                        (
                            "certificate_nonzero_coeffs",
                            jget(&entry_cert, "nonzero_coeffs"),
                        ),
                        ("system_sha256", jget(&entry, "system_sha256")),
                        ("candidates_sha256", jget(&entry, "candidates_sha256")),
                    ]);
                    let actual = J::obj([
                        ("accepted", jget(opt_doc, "accepted")),
                        ("rejected_irrelevant", jget(opt_doc, "rejected_irrelevant")),
                        ("final_rank", jget(opt_doc, "final_rank")),
                        ("final_nullspace_dim", jget(opt_doc, "final_nullspace_dim")),
                        ("certificate_digest", jget(&cert, "digest")),
                        ("certificate_scale", jget(&cert, "scale")),
                        ("certificate_nonzero_coeffs", jget(&cert, "nonzero_coeffs")),
                        (
                            "system_sha256",
                            J::str(sha256_file(&root.join(&system_rel)).unwrap_or_default()),
                        ),
                        (
                            "candidates_sha256",
                            J::str(sha256_file(&root.join(&candidates_rel)).unwrap_or_default()),
                        ),
                    ]);
                    let keys = [
                        "accepted",
                        "rejected_irrelevant",
                        "final_rank",
                        "final_nullspace_dim",
                        "certificate_digest",
                        "certificate_scale",
                        "certificate_nonzero_coeffs",
                        "system_sha256",
                        "candidates_sha256",
                    ];
                    let mut mismatched: Vec<String> = keys
                        .iter()
                        .filter(|k| expected.get(k) != actual.get(k))
                        .map(|k| k.to_string())
                        .collect();
                    mismatched.sort();
                    committed_match = mismatched.is_empty();
                    committed_detail = J::obj([
                        ("report", J::str(jstr(opt, "committed_baseline_report"))),
                        (
                            "mismatched_fields",
                            J::Arr(mismatched.into_iter().map(J::str).collect()),
                        ),
                        ("expected", expected),
                        ("actual", actual),
                    ]);
                } else {
                    committed_detail = J::obj([(
                        "error",
                        J::str(format!(
                            "GateError: system {system_rel} not in committed baseline report"
                        )),
                    )]);
                }
            }
            Err(error) => {
                committed_detail = J::obj([("error", J::str(format!("GateError: {error}")))]);
            }
        }
        conclusions_evidence = J::obj([
            ("optimized_equals_baseline_conclusion", J::Bool(equal_modes)),
            (
                "optimized_equals_baseline_certificate_bytes",
                J::Bool(cert_bytes_equal_modes),
            ),
            ("committed_baseline_match", J::Bool(committed_match)),
            ("committed_baseline", committed_detail),
            ("conclusion", opt_conclusion),
            ("baseline_conclusion", base_conclusion),
        ]);
        conclusions_ok = equal_modes && cert_bytes_equal_modes && committed_match;
    }
    let conclusions_field = if conclusions_ok {
        pass_field(conclusions_evidence)
    } else {
        fail_field(
            "mathematical-conclusion-or-baseline-mismatch",
            if conclusions_evidence
                .as_obj()
                .map(|o| !o.is_empty())
                .unwrap_or(false)
            {
                conclusions_evidence
            } else {
                J::obj([("error", J::str("no successful sample conclusions"))])
            },
        )
    };

    let mut reproducibility_evidence = J::obj(Vec::<(String, J)>::new());
    let mut reproducibility_ok = false;
    if sample_ok
        && opt_doc.is_some()
        && base_doc.is_some()
        && optimized_samples.len() >= 2
        && baseline_samples.len() >= 2
    {
        let opt_first = &optimized_samples[0];
        let opt_second = &optimized_samples[1];
        let base_first = &baseline_samples[0];
        let base_second = &baseline_samples[1];
        let opt_json_repeat = match (&opt_first.doc, &opt_second.doc) {
            (Some(a), Some(b)) => j_equal(a, b),
            _ => false,
        };
        let base_json_repeat = match (&base_first.doc, &base_second.doc) {
            (Some(a), Some(b)) => j_equal(a, b),
            _ => false,
        };
        let opt_cert_repeat = opt_first.certificate_sha256 == opt_second.certificate_sha256
            && opt_first.certificate_bytes == opt_second.certificate_bytes
            && !opt_first.certificate_bytes.is_empty();
        let base_cert_repeat = base_first.certificate_sha256 == base_second.certificate_sha256
            && base_first.certificate_bytes == base_second.certificate_bytes
            && !base_first.certificate_bytes.is_empty();
        let all_cert_same = optimized_samples
            .iter()
            .chain(baseline_samples.iter())
            .filter(|s| s.doc.is_some())
            .all(|s| {
                s.certificate_sha256 == opt_first.certificate_sha256
                    && s.certificate_bytes == opt_first.certificate_bytes
            });
        reproducibility_evidence = J::obj([
            ("optimized_repeat_json_equal", J::Bool(opt_json_repeat)),
            ("baseline_repeat_json_equal", J::Bool(base_json_repeat)),
            (
                "optimized_repeat_certificate_equal",
                J::Bool(opt_cert_repeat),
            ),
            (
                "baseline_repeat_certificate_equal",
                J::Bool(base_cert_repeat),
            ),
            ("all_samples_same_certificate_bytes", J::Bool(all_cert_same)),
            (
                "certificate_sha256",
                J::str(opt_first.certificate_sha256.clone()),
            ),
            (
                "certificate_digest",
                opt_first
                    .doc
                    .as_ref()
                    .and_then(|d| d.get("certificate"))
                    .and_then(|c| c.get("digest"))
                    .cloned()
                    .unwrap_or(J::Null),
            ),
            (
                "samples_repeated",
                J::int((optimized_samples.len() + baseline_samples.len()) as i64),
            ),
        ]);
        reproducibility_ok = opt_json_repeat
            && base_json_repeat
            && opt_cert_repeat
            && base_cert_repeat
            && all_cert_same;
    }
    let reproducibility_field = if reproducibility_ok {
        pass_field(reproducibility_evidence)
    } else {
        fail_field(
            "canonical-evidence-not-reproducible",
            if reproducibility_evidence
                .as_obj()
                .map(|o| !o.is_empty())
                .unwrap_or(false)
            {
                reproducibility_evidence
            } else {
                J::obj([("error", J::str("no successful repeated samples"))])
            },
        )
    };

    let mut stats_evidence = J::obj(Vec::<(String, J)>::new());
    let mut improvement_status = "fail";
    let mut improvement_reason = "benchmark-samples-missing-or-invalid";
    let mut improvement_claim = J::Null;
    if sample_ok {
        let opt_ms: Vec<f64> = optimized_samples
            .iter()
            .map(|s| s.elapsed_s * 1000.0)
            .collect();
        let base_ms: Vec<f64> = baseline_samples
            .iter()
            .map(|s| s.elapsed_s * 1000.0)
            .collect();
        let ratios: Vec<f64> = base_ms
            .iter()
            .zip(opt_ms.iter())
            .map(|(b, o)| if *o > 0.0 { b / o } else { 0.0 })
            .collect();
        let diffs: Vec<f64> = base_ms
            .iter()
            .zip(opt_ms.iter())
            .map(|(b, o)| b - o)
            .collect();
        let positives = diffs.iter().filter(|d| **d > 0.0).count() as i64;
        let negatives = diffs.iter().filter(|d| **d < 0.0).count() as i64;
        let ties = diffs.len() as i64 - positives - negatives;
        let (p_value, n_eff) = sign_test_p_value(positives, negatives);
        let median_ratio = median_of(&ratios)?;
        let min_ratio = ratios.iter().cloned().fold(f64::INFINITY, f64::min);
        let max_ratio = ratios.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let opt_ops = opt_doc
            .and_then(|d| d.get("ops"))
            .cloned()
            .unwrap_or(J::Null);
        let base_ops = base_doc
            .and_then(|d| d.get("ops"))
            .cloned()
            .unwrap_or(J::Null);
        let opt_total = opt_ops.get("total_terms").and_then(J::as_f64);
        let base_total = base_ops.get("total_terms").and_then(J::as_f64);
        let ops_reduction = match (opt_total, base_total) {
            (Some(o), Some(b)) if o > 0.0 => Some(b / o),
            _ => None,
        };
        let supported = median_ratio > 1.0 && p_value < 0.05 && positives > negatives;
        stats_evidence = J::obj([
            (
                "definition",
                J::str("paired fresh-process elapsed time (ms); deterministic adjacent-pair alternation of baseline and optimized order; exact two-sided sign test"),
            ),
            ("samples", J::int(samples)),
            (
                "optimized_ms",
                J::Arr(opt_ms.iter().map(|v| J::Float((v * 1e6).round() / 1e6)).collect()),
            ),
            (
                "baseline_ms",
                J::Arr(base_ms.iter().map(|v| J::Float((v * 1e6).round() / 1e6)).collect()),
            ),
            (
                "paired_speedup_ratios",
                J::Arr(ratios.iter().map(|v| J::Float((v * 1e6).round() / 1e6)).collect()),
            ),
            ("median_speedup", J::Float((median_ratio * 1e6).round() / 1e6)),
            ("min_speedup", J::Float((min_ratio * 1e6).round() / 1e6)),
            ("max_speedup", J::Float((max_ratio * 1e6).round() / 1e6)),
            (
                "median_optimized_ms",
                J::Float((median_of(&opt_ms)? * 1e6).round() / 1e6),
            ),
            (
                "median_baseline_ms",
                J::Float((median_of(&base_ms)? * 1e6).round() / 1e6),
            ),
            ("positive_pairs", J::int(positives)),
            ("negative_pairs", J::int(negatives)),
            ("ties", J::int(ties)),
            ("n_effective", J::int(n_eff)),
            ("sign_test_two_sided_p", J::Float(p_value)),
            ("alpha", J::Float(0.05)),
            ("ops_total_terms_optimized", opt_total.map(|v| J::Float(v)).unwrap_or(J::Null)),
            ("ops_total_terms_baseline", base_total.map(|v| J::Float(v)).unwrap_or(J::Null)),
            (
                "ops_reduction_factor",
                ops_reduction
                    .map(|v| J::Float((v * 1e6).round() / 1e6))
                    .unwrap_or(J::Null),
            ),
            ("supported", J::Bool(supported)),
        ]);
        if supported {
            improvement_status = "pass";
            improvement_reason = "";
            improvement_claim = J::obj([
                ("improvement_supported", J::Bool(true)),
                (
                    "median_speedup",
                    J::Float((median_ratio * 1e6).round() / 1e6),
                ),
                ("sign_test_two_sided_p", J::Float(p_value)),
                ("alpha", J::Float(0.05)),
                ("samples", J::int(samples)),
            ]);
        } else {
            improvement_status = "no-claim";
            improvement_reason = "improvement-not-statistically-supported";
            improvement_claim = J::Null;
        }
    }
    let improvement_field = field(
        improvement_status,
        improvement_reason,
        improvement_claim,
        "",
        stats_evidence.clone(),
    )?;

    Ok(J::obj([
        ("jobs", J::Arr(jobs)),
        (
            "samples",
            J::obj([
                (
                    "optimized",
                    J::Arr(optimized_samples.iter().map(Sample::to_j).collect()),
                ),
                (
                    "baseline",
                    J::Arr(baseline_samples.iter().map(Sample::to_j).collect()),
                ),
            ]),
        ),
        (
            "fields",
            J::obj([
                ("mathematical_conclusions_unchanged", conclusions_field),
                ("certificate_validity_independently_checked", cert_field),
                ("canonical_evidence_reproducible", reproducibility_field),
                ("cold_and_warm_benchmarks_reported", cold_and_warm_field),
                ("peak_memory_measured", peak_field),
                ("improvement_statistically_supported", improvement_field),
            ]),
        ),
        ("statistics", stats_evidence),
    ]))
}

pub fn check_task_isolation(
    root: &Path,
    policy: &J,
    jobs: &[J],
    _commands: &mut Vec<J>,
    _env: &BTreeMap<String, String>,
) -> J {
    let result = (|| -> Result<J, String> {
        let request = J::obj([
            ("jobs", J::Arr(jobs.to_vec())),
            ("shared_temp_dirs", J::Arr(Vec::new())),
        ]);
        let isolation_result = ap::check_isolation(policy, &request, "sealed")
            .map_err(|e| format!("PolicyRefusal: {}", e.reason))?;
        let server_result = ap::check_server_enforcement(policy, root)
            .map_err(|e| format!("PolicyRefusal: {}", e.reason))?;
        let mut image_audits: Vec<(String, J)> = Vec::new();
        let mut image_failures: Vec<String> = Vec::new();
        for arch in ["arm", "x86"] {
            let image_dir = root.join(format!(".bench/sealed-clean/{arch}/image"));
            let meta_path = root.join(format!("research/sealed/sealed-clean/meta.{arch}.ml"));
            if !image_dir.join("manifest.json").is_file() {
                image_audits.push((
                    arch.to_string(),
                    J::obj([
                        ("present", J::Bool(false)),
                        ("ok", J::Null),
                        ("reason", J::str("image-absent")),
                    ]),
                ));
                continue;
            }
            let mut buf = Vec::new();
            let mut cursor = std::io::Cursor::new(&mut buf);
            let code = sealed_clean_image::audit_image(
                &image_dir,
                if meta_path.is_file() {
                    Some(&meta_path)
                } else {
                    None
                },
                &mut cursor,
            );
            let stdout_text = String::from_utf8_lossy(&buf).into_owned();
            let ok = code == 0 && stdout_text.contains("SEALED_CLEAN_IMAGE_AUDIT_OK");
            if !ok {
                image_failures.push(format!("{arch}:rc={code}"));
            }
            let last_line = stdout_text.trim().lines().last().unwrap_or("").to_string();
            image_audits.push((
                arch.to_string(),
                J::obj([
                    ("present", J::Bool(true)),
                    ("ok", J::Bool(ok)),
                    ("rc", J::int(code as i64)),
                    (
                        "manifest_sha256",
                        J::str(sha256_file(&image_dir.join("manifest.json")).unwrap_or_default()),
                    ),
                    ("stdout_tail", J::str(excerpt(&last_line, 300))),
                    ("stderr_excerpt", J::str("")),
                ]),
            ));
        }
        let ok = isolation_result.get("ok").and_then(J::as_bool) == Some(true)
            && server_result.get("ok").and_then(J::as_bool) == Some(true)
            && image_failures.is_empty();
        let evidence = J::obj([
            ("isolation_request_summary", isolation_result),
            ("jobs_checked", J::int(jobs.len() as i64)),
            ("server_enforcement", server_result),
            ("sealed_clean_image_audits", J::obj(image_audits)),
            (
                "image_failures",
                J::Arr(image_failures.iter().cloned().map(J::str).collect()),
            ),
            (
                "live_selftests",
                J::obj([
                    ("status", J::str("not-run")),
                    (
                        "reason",
                        J::str("gate checks the policy/isolation primitives and audits the prebuilt images; tools/sealed_clean_fork_selftest.py and tools/sealed_clean_parallel_selftest.py remain the live controls (not rerun here)"),
                    ),
                ]),
            ),
        ]);
        Ok(if ok {
            pass_field(evidence)
        } else {
            fail_field("task-isolation-or-image-audit-failed", evidence)
        })
    })();
    result.unwrap_or_else(|e| gate_error_field(&e, "check-error"))
}

pub fn check_proof_access(
    root: &Path,
    _commands: &mut Vec<J>,
    _env: &BTreeMap<String, String>,
) -> J {
    let state_path = root.join(".bench/proof-access-state.json");
    let status_result = proof_access::status(root, &state_path, None);
    let (status_rc, status_doc) = match status_result {
        Ok(doc) => (0i64, doc),
        Err(error) => (1i64, J::obj([("error", J::str(error.0))])),
    };
    let log_path = root.join("research/axis-a/proof-consultations.jsonl");
    let lines = fs::read_to_string(&log_path)
        .map(|t| t.lines().count())
        .unwrap_or(0) as i64;
    let ok = status_rc == 0
        && status_doc.get("content_read").and_then(J::as_bool) == Some(false)
        && status_doc.get("locked").and_then(J::as_bool) == Some(true)
        && lines == 0;
    J::obj([
        ("name", J::str("proof_access_zero_exposure")),
        ("ok", J::Bool(ok)),
        (
            "reason",
            J::str(if ok {
                ""
            } else {
                "proof-access-or-exposure-log-not-zero"
            }),
        ),
        (
            "evidence",
            J::obj([
                ("status_rc", J::int(status_rc)),
                ("content_read", jget(&status_doc, "content_read")),
                ("locked", jget(&status_doc, "locked")),
                ("exposure_log", jget(&status_doc, "exposure_log")),
                ("exposure_log_lines", J::int(lines)),
                ("counts", jget(&status_doc, "counts")),
            ]),
        ),
    ])
}

pub fn check_blob_sizes(root: &Path, candidate: &J) -> J {
    let mut paths: Vec<PathBuf> = vec![root.join(
        candidate
            .get("optimization")
            .and_then(|o| o.get("tool"))
            .map(J::py_str)
            .unwrap_or_default(),
    )];
    if let Some(scan) = candidate
        .get("optimization")
        .and_then(|o| o.get("static_scan_sources"))
        .and_then(J::as_arr)
    {
        for rel in scan {
            paths.push(root.join(rel.py_str()));
        }
    }
    let mut oversized: Vec<J> = Vec::new();
    let mut sizes: Vec<(String, J)> = Vec::new();
    for path in paths {
        if !path.is_file() {
            continue;
        }
        let size = fs::metadata(&path).map(|m| m.len() as i64).unwrap_or(0);
        let rel = relpath(&path, root);
        sizes.push((rel.clone(), J::int(size)));
        if size > MAX_EVIDENCE_BLOB_BYTES {
            oversized.push(J::obj([("path", J::str(rel)), ("bytes", J::int(size))]));
        }
    }
    let ok = oversized.is_empty();
    J::obj([
        ("name", J::str("blob_size_limit")),
        ("ok", J::Bool(ok)),
        (
            "reason",
            J::str(if ok { "" } else { "evidence-blob-over-8mb" }),
        ),
        (
            "evidence",
            J::obj([
                ("limit_bytes", J::int(MAX_EVIDENCE_BLOB_BYTES)),
                ("sizes", J::obj(sizes)),
                ("oversized", J::Arr(oversized)),
            ]),
        ),
    ])
}

pub fn decide(fields: &[(String, J)], extra_checks: &[J]) -> J {
    let present: BTreeSet<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
    let missing: Vec<String> = REQUIRED_FIELDS
        .iter()
        .filter(|name| !present.contains(**name))
        .map(|s| s.to_string())
        .collect();
    let mut failed = Vec::new();
    let mut passed = Vec::new();
    let mut no_claim = Vec::new();
    for name in REQUIRED_FIELDS {
        let Some((_, item)) = fields.iter().find(|(k, _)| k == name) else {
            continue;
        };
        let status = item.get("status").and_then(J::as_str).unwrap_or("");
        if status == "pass" {
            passed.push(name.to_string());
        } else if name == "improvement_statistically_supported"
            && status == "no-claim"
            && item.get("claim").map(|v| v.is_null()).unwrap_or(true)
            && !item
                .get("reason")
                .and_then(J::as_str)
                .unwrap_or("")
                .is_empty()
        {
            no_claim.push(name.to_string());
        } else {
            failed.push(name.to_string());
        }
    }
    let extra_failed: Vec<String> = extra_checks
        .iter()
        .filter(|item| item.get("ok").and_then(J::as_bool) != Some(true))
        .map(|item| jstr(item, "name"))
        .collect();
    let ok = missing.is_empty() && failed.is_empty() && extra_failed.is_empty();
    J::obj([
        ("ok", J::Bool(ok)),
        ("passed", J::Arr(passed.into_iter().map(J::str).collect())),
        (
            "no_claim",
            J::Arr(no_claim.into_iter().map(J::str).collect()),
        ),
        ("failed", J::Arr(failed.into_iter().map(J::str).collect())),
        ("missing", J::Arr(missing.into_iter().map(J::str).collect())),
        (
            "extra_failed",
            J::Arr(extra_failed.into_iter().map(J::str).collect()),
        ),
    ])
}

pub fn run_gate(
    root: &Path,
    candidate_path: &Path,
    workdir: &Path,
    out_path: Option<&Path>,
) -> Result<J, String> {
    let root = gov_util::realpath_py(root);
    let candidate_path = if candidate_path.is_absolute() {
        candidate_path.to_path_buf()
    } else {
        root.join(candidate_path)
    };
    let candidate = load_candidate(&scc_realpath(&candidate_path), &root)?;
    let base_ref = jstr(&candidate, "base_ref");
    let base_sha = git_resolve(&root, &base_ref)?;
    let work = if workdir.is_absolute() {
        scc_realpath(workdir)
    } else {
        scc_realpath(&root.join(workdir))
    };
    if work.exists() {
        let _ = fs::remove_dir_all(&work);
    }
    fs::create_dir_all(&work).map_err(|e| format!("{e}"))?;
    let _ = fs::set_permissions(&work, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let env = sibling_env(&work);
    let mut commands: Vec<J> = Vec::new();
    let mut fields: Vec<(String, J)> = Vec::new();

    fields.push((
        "accepted_obligations_no_regressions".to_string(),
        check_accepted_obligations(&root, &base_sha),
    ));
    fields.push((
        "g3_soundness_obligations_preserved_or_strengthened".to_string(),
        check_g3(&root, &base_sha),
    ));
    fields.push((
        "permitted_dependencies_unchanged".to_string(),
        check_permitted_dependencies(&root, &base_sha, &candidate),
    ));
    let policy = ap::load_policy(&root, None).map_err(|e| format!("{}: {}", e.reason, e.detail))?;
    fields.push((
        "sealed_information_flow_no_new_channels".to_string(),
        check_sealed_information_flow(&root, &candidate, &work, &env, &mut commands),
    ));
    fields.push((
        "contamination_tests_pass".to_string(),
        check_contamination(&root, &env, &mut commands),
    ));
    let opt = candidate.get("optimization").unwrap();
    let tool_bin = compile_binary(
        &root,
        &jstr(opt, "tool"),
        &work.join("build/incremental_dsfb"),
        &env,
        &mut commands,
        "compile-candidate-tool",
    )?;
    let native_bin = compile_binary(
        &root,
        &jstr(opt, "native_check"),
        &work.join("build/native_arith_check"),
        &env,
        &mut commands,
        "compile-native-check",
    )?;
    let benchmark = run_benchmark_checks(
        &root,
        &candidate,
        &tool_bin,
        &native_bin,
        &work,
        &env,
        &mut commands,
    )?;
    if let Some(J::Obj(extra)) = benchmark.get("fields") {
        for (key, value) in extra {
            fields.push((key.clone(), value.clone()));
        }
    }
    let jobs = benchmark
        .get("jobs")
        .and_then(J::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    fields.push((
        "task_isolation_preserved".to_string(),
        check_task_isolation(&root, &policy, &jobs, &mut commands, &env),
    ));
    let extras = vec![
        check_proof_access(&root, &mut commands, &env),
        check_blob_sizes(&root, &candidate),
    ];
    let decision = decide(&fields, &extras);
    let field_names = fields
        .iter()
        .map(|(k, _)| k.clone())
        .collect::<BTreeSet<String>>();
    let mut ordered_fields = Vec::new();
    for name in REQUIRED_FIELDS {
        if let Some((_, value)) = fields.iter().find(|(k, _)| k == name) {
            ordered_fields.push((name.to_string(), value.clone()));
        }
    }
    let _ = field_names;
    let candidate_obj = J::obj([
        ("path", J::str(relpath(&candidate_path, &root))),
        (
            "sha256",
            J::str(sha256_file(&candidate_path).unwrap_or_default()),
        ),
        ("name", jget(&candidate, "name")),
        ("task_id", jget(&candidate, "task_id")),
        ("kind", jget(&candidate, "kind")),
        ("mode", jget(&candidate, "mode")),
        ("base_ref", J::str(base_ref)),
        ("base_sha", J::str(base_sha)),
        ("cap_gb", jget(&candidate, "cap_gb")),
        (
            "parallel_heavy_processes",
            jget(&candidate, "parallel_heavy_processes"),
        ),
        ("optimization", jget(&candidate, "optimization")),
    ]);
    let report = J::obj([
        ("schema", J::str(SCHEMA)),
        ("protocol", J::str(PROTOCOL)),
        ("generated_by", J::str("tools/sealed_perf_gate.py")),
        ("candidate", candidate_obj),
        ("fields", J::obj(ordered_fields)),
        ("extra_checks", J::Arr(extras)),
        (
            "benchmarks",
            J::obj([
                (
                    "statistics",
                    benchmark.get("statistics").cloned().unwrap_or(J::Null),
                ),
                (
                    "samples",
                    benchmark.get("samples").cloned().unwrap_or(J::Null),
                ),
            ]),
        ),
        ("commands", J::Arr(commands)),
        ("decision", decision.clone()),
        (
            "ok",
            decision.get("ok").cloned().unwrap_or(J::Bool(false)),
        ),
        (
            "limits",
            J::Arr(vec![
                J::str("Policy plus executable tests, not a MAC or mechanised noninterference proof."),
                J::str("No HOL Light/kernel timing, kernel speedup, coverage, admission, reserve, synthesis or G3-closure claim."),
                J::str("The benchmark is an isolated exact-arithmetic tool comparison on committed logical fixtures; cold is the first fresh process per mode and warm is the tool's in-process warmup/iterations benchmark."),
                J::str("Peak memory is the tool's own /proc/self/status VmHWM; it is a per-process maximum, not aggregate tree accounting; the gate itself is run under tools/cap.sh 16G, one heavy process at a time."),
                J::str("Live fork/parallel server selftests are existing controls and were not rerun by this gate; committed image manifests are verified and prebuilt images are audited when present."),
                J::str("src/** is unchanged; frozen manifests/pins were verified unchanged rather than refrozen."),
            ]),
        ),
    ]);
    if let Some(out) = out_path {
        let out = if out.is_absolute() {
            out.to_path_buf()
        } else {
            root.join(out)
        };
        if let Some(parent) = out.parent() {
            let _ = fs::create_dir_all(parent);
        }
        // Preserve insertion order and indent=2 (no sort_keys) as Python does.
        let _ = fs::write(&out, format!("{}\n", report.dumps_pretty(2, false, true)));
    }
    Ok(report)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = scc::repo_root();
    let mut i = 0usize;
    let mut command = String::new();
    let mut candidate = String::new();
    let mut workdir = ".bench/t11111616/gate".to_string();
    let mut out = String::new();
    while i < argv.len() {
        let key = argv[i].as_str();
        let mut take = || -> Option<String> {
            if i + 1 >= argv.len() {
                return None;
            }
            let v = argv[i + 1].clone();
            i += 2;
            Some(v)
        };
        match key {
            "--root" => root = PathBuf::from(take().unwrap_or_default()),
            "run" => {
                command = "run".to_string();
                i += 1;
            }
            "--candidate" => candidate = take().unwrap_or_default(),
            "--workdir" => workdir = take().unwrap_or_default(),
            "--out" => out = take().unwrap_or_default(),
            "-h" | "--help" => {
                println!("usage: sealed_perf_gate [--root DIR] run --candidate FILE [--workdir DIR] [--out FILE]");
                return 0;
            }
            other => {
                eprintln!("sealed_perf_gate: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    if command != "run" {
        eprintln!("sealed_perf_gate: error: the following arguments are required: command");
        return 2;
    }
    if candidate.is_empty() {
        eprintln!("sealed_perf_gate: error: the following arguments are required: --candidate");
        return 2;
    }
    let root = scc_realpath(&root);
    let out_path = if out.is_empty() {
        None
    } else {
        Some(PathBuf::from(&out))
    };
    let report = match run_gate(
        &root,
        Path::new(&candidate),
        Path::new(&workdir),
        out_path.as_deref(),
    ) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("sealed_perf_gate: refused: {error}");
            return 2;
        }
    };
    let decision = report.get("decision").cloned().unwrap_or(J::Null);
    let passed = decision
        .get("passed")
        .and_then(J::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    println!(
        "sealed_perf_gate: ok={} passed={}/{} no_claim={} failed={} missing={} extra_failed={}",
        if report.get("ok").and_then(J::as_bool) == Some(true) {
            "true"
        } else {
            "false"
        },
        passed,
        REQUIRED_FIELDS.len(),
        list_py(decision.get("no_claim")),
        list_py(decision.get("failed")),
        list_py(decision.get("missing")),
        list_py(decision.get("extra_failed"))
    );
    if report.get("ok").and_then(J::as_bool) != Some(true) {
        eprintln!("sealed_perf_gate: FAILED closed");
        return 1;
    }
    0
}

fn list_py(value: Option<&J>) -> String {
    match value {
        Some(J::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| v.py_repr())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => "[]".to_string(),
    }
}

#[allow(dead_code)]
fn _unused_jval(v: &J) -> Option<&J> {
    jval(v, "x")
}

//! `mem_policy` — evidence-based host memory policy (decision 0027).
//!
//! Native Rust port of `tools/mem_policy.py`: reserve and exclusive-host host
//! safety gates with cgroup v2, PSI, swap, lock and competitor checks. Reads the
//! same test seams through environment variables. **Not on the verdict path.**

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::measurement_util::{default_root, fmt_fixed};

pub const GIB: i64 = 1024 * 1024 * 1024;
pub const KIB: i64 = 1024;
pub const DEFAULT_RESERVE_KB: i64 = 8 * 1024 * 1024;
pub const DEFAULT_HEAVY_BYTES: i64 = GIB;
pub const DEFAULT_PSI_FULL_MAX: f64 = 10.0;
pub const DEFAULT_PSI_SOME_MAX: f64 = 50.0;

fn env_path(name: &str, default: &str) -> String {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => value,
        _ => default.to_string(),
    }
}

fn os_error_text(error: &std::io::Error, path: &Path) -> String {
    let code = error.raw_os_error().unwrap_or(0);
    let message = match error.kind() {
        std::io::ErrorKind::NotFound => "No such file or directory".to_string(),
        std::io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        _ => error.to_string(),
    };
    format!("[Errno {code}] {message}: '{}'", path.display())
}

pub fn parse_meminfo(path: &Path) -> (std::collections::BTreeMap<String, i64>, Option<String>) {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            return (
                std::collections::BTreeMap::new(),
                Some(format!(
                    "meminfo_unreadable:{}",
                    os_error_text(&error, path)
                )),
            )
        }
    };
    let mut values = std::collections::BTreeMap::new();
    for line in gov_util::splitlines_py(&text) {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let parts: Vec<&str> = rest.split_whitespace().collect();
        let Some(first) = parts.first() else {
            continue;
        };
        if let Ok(value) = first.parse::<i64>() {
            values.insert(key.trim().to_string(), value);
        }
    }
    (values, None)
}

pub fn parse_pressure(path: &Path) -> (std::collections::BTreeMap<String, f64>, Option<String>) {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => {
            return (
                std::collections::BTreeMap::new(),
                Some("psi_unavailable".to_string()),
            )
        }
    };
    let mut result = std::collections::BTreeMap::new();
    for line in gov_util::splitlines_py(&text) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() || !matches!(parts[0], "some" | "full") {
            continue;
        }
        for part in &parts[1..] {
            if let Some(value) = part.strip_prefix("avg10=") {
                match value.parse::<f64>() {
                    Ok(number) => {
                        result.insert(parts[0].to_string(), number);
                    }
                    Err(_) => {
                        return (
                            std::collections::BTreeMap::new(),
                            Some("psi_unavailable".to_string()),
                        )
                    }
                }
                break;
            }
        }
    }
    if !result.contains_key("some") || !result.contains_key("full") {
        return (
            std::collections::BTreeMap::new(),
            Some("psi_unavailable".to_string()),
        );
    }
    (result, None)
}

pub fn cgroup_v2_checks(
    mounts_path: &Path,
    root: &Path,
    self_cgroup_path: &Path,
    cap_bytes: i64,
) -> (Vec<(String, String)>, Vec<String>) {
    use crate::tools::measurement_util::PValue;
    let mut info: Vec<(String, String)> = vec![
        ("mount".to_string(), "unknown".to_string()),
        ("controller".to_string(), "unknown".to_string()),
        ("path".to_string(), "unknown".to_string()),
        ("current_bytes".to_string(), "unknown".to_string()),
        ("effective_max".to_string(), "unknown".to_string()),
    ];
    let set = |info: &mut Vec<(String, String)>, key: &str, value: String| {
        if let Some((_, slot)) = info.iter_mut().find(|(name, _)| name == key) {
            *slot = value;
        }
    };
    let mut blockers: Vec<String> = Vec::new();
    match fs::read_to_string(mounts_path) {
        Ok(mounts) => {
            let v2 = gov_util::splitlines_py(&mounts).iter().any(|line| {
                let fields: Vec<&str> = line.split_whitespace().collect();
                fields.len() >= 3 && fields[2] == "cgroup2"
            });
            if v2 {
                set(&mut info, "mount", "yes".to_string());
            } else {
                set(&mut info, "mount", "no".to_string());
                blockers.push("cgroup_v2_mount_missing".to_string());
            }
        }
        Err(_) => {
            set(&mut info, "mount", "unknown".to_string());
            blockers.push("cgroup_v2_mount_missing".to_string());
        }
    }
    match fs::read_to_string(root.join("cgroup.controllers")) {
        Ok(controllers) => {
            if controllers.split_whitespace().any(|word| word == "memory") {
                set(&mut info, "controller", "yes".to_string());
            } else {
                set(&mut info, "controller", "no".to_string());
                blockers.push("cgroup_memory_controller_unavailable".to_string());
            }
        }
        Err(_) => {
            set(&mut info, "controller", "unknown".to_string());
            blockers.push("cgroup_memory_controller_unavailable".to_string());
        }
    }
    let mut cg_path = String::new();
    if let Ok(text) = fs::read_to_string(self_cgroup_path) {
        for line in gov_util::splitlines_py(&text) {
            if line.starts_with("0::") {
                cg_path = line
                    .split_once("::")
                    .map(|(_, rest)| rest.to_string())
                    .unwrap_or_default();
                break;
            }
        }
    }
    if !cg_path.starts_with('/') {
        set(&mut info, "path", "unknown".to_string());
        blockers.push("cgroup_v2_not_found".to_string());
        return (info, blockers);
    }
    set(&mut info, "path", cg_path.clone());
    let cgdir = root.join(cg_path.trim_start_matches('/'));
    let current_text = match fs::read_to_string(cgdir.join("memory.current")) {
        Ok(text) => text,
        Err(_) => {
            set(&mut info, "current_bytes", "unknown".to_string());
            blockers.push("cgroup_current_unreadable".to_string());
            return (info, blockers);
        }
    };
    let current_trimmed = current_text.trim();
    match current_trimmed.parse::<i64>() {
        Ok(current_bytes) => set(&mut info, "current_bytes", current_bytes.to_string()),
        Err(_) => {
            set(&mut info, "current_bytes", "unknown".to_string());
            blockers.push("cgroup_current_unreadable".to_string());
            return (info, blockers);
        }
    }
    let parts: Vec<&str> = cg_path.split('/').filter(|part| !part.is_empty()).collect();
    let mut prefixes: Vec<PathBuf> = Vec::new();
    for i in (1..=parts.len()).rev() {
        let mut path = root.to_path_buf();
        for part in &parts[..i] {
            path = path.join(part);
        }
        prefixes.push(path);
    }
    prefixes.push(root.to_path_buf());
    let mut finite: Vec<i64> = Vec::new();
    for prefix in prefixes {
        let max_path = prefix.join("memory.max");
        if !max_path.exists() {
            continue;
        }
        let value = match fs::read_to_string(&max_path) {
            Ok(text) => text.trim().to_string(),
            Err(_) => continue,
        };
        if value == "max" {
            continue;
        }
        if let Ok(parsed) = value.parse::<i64>() {
            finite.push(parsed);
        }
    }
    if finite.is_empty() {
        set(&mut info, "effective_max", "max".to_string());
    } else {
        let effective = *finite.iter().min().unwrap();
        set(&mut info, "effective_max", effective.to_string());
        if effective < cap_bytes {
            blockers.push("ancestor_cgroup_max_lt_cap".to_string());
        }
    }
    let _ = PValue::Null;
    (info, blockers)
}

pub fn parse_swaps(
    path: &Path,
    swap_total_kb: Option<i64>,
) -> (Option<bool>, Vec<String>, Option<String>) {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => return (None, Vec::new(), Some("swap_state_unknown".to_string())),
    };
    let mut devices: Vec<String> = Vec::new();
    for line in gov_util::splitlines_py(&text) {
        let stripped = line.trim();
        if stripped.is_empty() {
            continue;
        }
        if stripped.to_ascii_lowercase().starts_with("filename") {
            continue;
        }
        if let Some(first) = stripped.split_whitespace().next() {
            devices.push(first.to_string());
        }
    }
    let Some(total) = swap_total_kb else {
        return (None, devices, Some("swap_state_unknown".to_string()));
    };
    if !devices.is_empty() || total > 0 {
        return (Some(true), devices, None);
    }
    (Some(false), Vec::new(), None)
}

pub fn pid_alive(pid: i64) -> bool {
    if pid <= 0 || pid > i32::MAX as i64 {
        return false;
    }
    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if rc == 0 {
        return true;
    }
    let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    errno == libc::EPERM
}

pub fn lock_state(lock_file: &Path, lock_dir: &Path) -> (String, String) {
    if lock_dir.exists() {
        let raw = match fs::read_to_string(lock_dir.join("pid")) {
            Ok(raw) => raw.trim().to_string(),
            Err(_) => return ("unknown".to_string(), "lock_dir_pid_unreadable".to_string()),
        };
        if raw.is_empty() || !raw.chars().all(|ch| ch.is_ascii_digit()) {
            return ("unknown".to_string(), "lock_dir_pid_invalid".to_string());
        }
        let pid = match raw.parse::<i64>() {
            Ok(pid) if pid > 0 => pid,
            _ => return ("unknown".to_string(), "lock_dir_pid_invalid".to_string()),
        };
        if pid_alive(pid) {
            return ("held".to_string(), format!("dir_pid={pid}"));
        }
        return ("free".to_string(), format!("dir_stale_pid={pid}"));
    }
    if !lock_file.exists() {
        return ("unknown".to_string(), "lock_file_missing".to_string());
    }
    let file = match fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(lock_file)
    {
        Ok(file) => file,
        Err(_) => match fs::OpenOptions::new().read(true).open(lock_file) {
            Ok(file) => file,
            Err(_) => return ("unknown".to_string(), "lock_file_unreadable".to_string()),
        },
    };
    let fd = file.as_raw_fd();
    let rc = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        if errno == libc::EWOULDBLOCK || errno == libc::EAGAIN {
            return ("held".to_string(), "flock_busy".to_string());
        }
        return ("unknown".to_string(), "flock_error".to_string());
    }
    unsafe {
        libc::flock(fd, libc::LOCK_UN);
    }
    drop(file);
    ("free".to_string(), "flock_free".to_string())
}

pub fn sanitize(text: &str) -> String {
    let trimmed = text.trim();
    let cleaned: String = trimmed
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || matches!(ch, '.' | '_' | ':' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "none".to_string()
    } else {
        cleaned.chars().take(80).collect()
    }
}

type ProcInfo = (i64, String, i64, i64);

pub fn scan_competitors(
    proc_dir: &Path,
    threshold_bytes: i64,
    exclude_pids: &BTreeSet<i64>,
    baseline_pids: &[i64],
) -> (Vec<ProcInfo>, Vec<ProcInfo>, Option<String>) {
    if !proc_dir.is_dir() {
        return (Vec::new(), Vec::new(), Some("proc_unreadable".to_string()));
    }
    let entries = match fs::read_dir(proc_dir) {
        Ok(read) => read
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .collect::<Vec<_>>(),
        Err(_) => return (Vec::new(), Vec::new(), Some("proc_unreadable".to_string())),
    };
    let mut seen_baseline: BTreeSet<i64> = BTreeSet::new();
    let mut competitors: Vec<ProcInfo> = Vec::new();
    let mut baseline_info: Vec<ProcInfo> = Vec::new();
    for entry in entries {
        let name = match entry.file_name().and_then(|name| name.to_str()) {
            Some(name) => name.to_string(),
            None => continue,
        };
        if name.is_empty() || !name.chars().all(|ch| ch.is_ascii_digit()) {
            continue;
        }
        let pid = match name.parse::<i64>() {
            Ok(pid) => pid,
            Err(_) => continue,
        };
        if exclude_pids.contains(&pid) {
            continue;
        }
        let status_text = match fs::read_to_string(entry.join("status")) {
            Ok(text) => text,
            Err(_) => continue,
        };
        let mut comm = "unknown".to_string();
        let mut rss_kb: i64 = 0;
        for line in gov_util::splitlines_py(&status_text) {
            if let Some(rest) = line.strip_prefix("Name:") {
                let value = rest.trim();
                comm = if value.is_empty() {
                    "unknown".to_string()
                } else {
                    value.to_string()
                };
            } else if line.starts_with("VmRSS:") {
                rss_kb = line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|token| token.parse::<i64>().ok())
                    .unwrap_or(0);
            }
        }
        let mut metric_kb = rss_kb;
        if let Ok(rollup) = fs::read_to_string(entry.join("smaps_rollup")) {
            for line in gov_util::splitlines_py(&rollup) {
                if line.starts_with("Pss:") {
                    if let Some(value) = line
                        .split_whitespace()
                        .nth(1)
                        .and_then(|token| token.parse::<i64>().ok())
                    {
                        metric_kb = value;
                    }
                    break;
                }
            }
        }
        let metric_bytes = metric_kb * KIB;
        if baseline_pids.contains(&pid) {
            seen_baseline.insert(pid);
            baseline_info.push((pid, comm, metric_kb, rss_kb));
            continue;
        }
        if metric_bytes >= threshold_bytes {
            competitors.push((pid, comm, metric_kb, rss_kb));
        }
    }
    let missing: Vec<String> = baseline_pids
        .iter()
        .filter(|pid| !seen_baseline.contains(pid))
        .map(|pid| pid.to_string())
        .collect();
    if !missing.is_empty() {
        return (
            competitors,
            baseline_info,
            Some(format!("baseline_pid_missing:{}", missing.join(","))),
        );
    }
    competitors.sort_by(|a, b| b.2.cmp(&a.2));
    (competitors, baseline_info, None)
}

struct EvalArgs {
    command: String,
    policy: String,
    cap_kb: i64,
    reserve_kb: Option<i64>,
    margin_kb: Option<i64>,
    exclusive_host: bool,
    exclusive_intent: String,
    baseline_pid: Vec<i64>,
    exclude_pid: Vec<i64>,
    cgroup_only: bool,
    psi_full_max: f64,
    psi_some_max: f64,
    heavy_threshold_bytes: i64,
    meminfo: Option<String>,
    pressure: Option<String>,
    swaps: Option<String>,
    self_cgroup: Option<String>,
    mounts: Option<String>,
    cgroup_root: Option<String>,
    proc: Option<String>,
    lock_file: Option<String>,
    lock_dir: Option<String>,
}

struct Evaluation {
    fields: Vec<(String, String)>,
    blockers: Vec<String>,
}

fn evaluate(args: &EvalArgs) -> Result<Evaluation, String> {
    let policy = args.policy.as_str();
    let exclusive = args.exclusive_host;
    if exclusive && policy != "reserve" {
        return Err("--exclusive-host requires policy=reserve".to_string());
    }
    let reserve_kb = args.reserve_kb.unwrap_or(DEFAULT_RESERVE_KB);
    if reserve_kb <= 0 {
        return Err("--reserve-kb must be positive".to_string());
    }
    let margin_kb = if exclusive {
        args.margin_kb.unwrap_or(reserve_kb)
    } else {
        if args.margin_kb.is_some() {
            return Err("--margin-kb requires --exclusive-host".to_string());
        }
        reserve_kb
    };
    if margin_kb <= 0 {
        return Err("margin must be positive".to_string());
    }
    if args.cap_kb <= 0 {
        return Err("--cap-kb must be positive".to_string());
    }
    if args.psi_full_max < 0.0 || args.psi_some_max < 0.0 {
        return Err("PSI thresholds must be non-negative".to_string());
    }
    if args.heavy_threshold_bytes <= 0 {
        return Err("--heavy-threshold-bytes must be positive".to_string());
    }
    let meminfo_path = PathBuf::from(
        args.meminfo
            .clone()
            .unwrap_or_else(|| env_path("MEM_POLICY_MEMINFO", "/proc/meminfo")),
    );
    let pressure_path = PathBuf::from(
        args.pressure
            .clone()
            .unwrap_or_else(|| env_path("MEM_POLICY_PRESSURE", "/proc/pressure/memory")),
    );
    let swaps_path = PathBuf::from(
        args.swaps
            .clone()
            .unwrap_or_else(|| env_path("MEM_POLICY_SWAPS", "/proc/swaps")),
    );
    let self_cgroup_path = PathBuf::from(
        args.self_cgroup
            .clone()
            .unwrap_or_else(|| env_path("MEM_POLICY_SELF_CGROUP", "/proc/self/cgroup")),
    );
    let mounts_path = PathBuf::from(
        args.mounts
            .clone()
            .unwrap_or_else(|| env_path("MEM_POLICY_MOUNTS", "/proc/mounts")),
    );
    let cgroup_root = PathBuf::from(
        args.cgroup_root
            .clone()
            .unwrap_or_else(|| env_path("MEM_POLICY_CGROUP_ROOT", "/sys/fs/cgroup")),
    );
    let proc_dir = PathBuf::from(
        args.proc
            .clone()
            .unwrap_or_else(|| env_path("MEM_POLICY_PROC", "/proc")),
    );
    let default_lock_file = default_root().join(".bench").join(".heavy.lock");
    let default_lock_dir = default_root().join(".bench").join(".heavy.lock.d");
    let lock_file =
        PathBuf::from(args.lock_file.clone().unwrap_or_else(|| {
            env_path("MEM_POLICY_LOCK_FILE", &default_lock_file.to_string_lossy())
        }));
    let lock_dir =
        PathBuf::from(args.lock_dir.clone().unwrap_or_else(|| {
            env_path("MEM_POLICY_LOCK_DIR", &default_lock_dir.to_string_lossy())
        }));

    let cap_bytes = args.cap_kb * KIB;
    let reserve_bytes = reserve_kb * KIB;
    let margin_bytes = margin_kb * KIB;
    let required_bytes = cap_bytes + margin_bytes;
    let mut blockers: Vec<String> = Vec::new();
    let (meminfo, meminfo_err) = parse_meminfo(&meminfo_path);
    let available_kb = meminfo.get("MemAvailable").copied();
    let swap_total_kb = meminfo.get("SwapTotal").copied();
    let available_bytes =
        if meminfo_err.is_some() || available_kb.is_none() || available_kb.unwrap_or(-1) < 0 {
            blockers.push("meminfo_unavailable".to_string());
            0i64
        } else {
            available_kb.unwrap() * KIB
        };
    let max_safe_bytes = (available_bytes - margin_bytes).max(0);
    let max_safe_cap_gb = max_safe_bytes / GIB;
    let (psi, psi_err) = parse_pressure(&pressure_path);
    let mut psi_state = "ok";
    if let Some(error) = &psi_err {
        psi_state = "unavailable";
        blockers.push(error.clone());
    } else {
        if psi.get("full").copied().unwrap_or(0.0) > args.psi_full_max {
            psi_state = "high_full";
            blockers.push("psi_full_high".to_string());
        }
        if psi.get("some").copied().unwrap_or(0.0) > args.psi_some_max {
            psi_state = "high_some";
            blockers.push("psi_some_high".to_string());
        }
    }
    let (cg_info, cg_blockers) =
        cgroup_v2_checks(&mounts_path, &cgroup_root, &self_cgroup_path, cap_bytes);
    blockers.extend(cg_blockers);
    let containment = if args.cgroup_only {
        "cgroup_only"
    } else {
        "unverified"
    };
    if !args.cgroup_only {
        blockers.push("containment_unverified".to_string());
    }
    if available_bytes < required_bytes {
        blockers.push(
            if exclusive {
                "available_lt_cap_plus_margin"
            } else {
                "available_lt_cap_plus_reserve"
            }
            .to_string(),
        );
    }
    let (swap_active, swap_devices, swap_err) = parse_swaps(&swaps_path, swap_total_kb);
    if exclusive {
        if let Some(error) = &swap_err {
            blockers.push(error.clone());
        } else if swap_active == Some(true) {
            blockers.push("swap_on".to_string());
        }
    }
    let mut lock_val = "not_checked".to_string();
    let mut lock_detail = "none".to_string();
    let mut heavy_competitors: Vec<ProcInfo> = Vec::new();
    let mut heavy_pids_text = "none".to_string();
    let mut baseline_pids_text = "none".to_string();
    let mut intent_text = "none".to_string();
    if exclusive {
        let intent_raw = args.exclusive_intent.trim().to_string();
        if intent_raw.is_empty() {
            blockers.push("exclusive_intent_missing".to_string());
        }
        intent_text = if intent_raw.is_empty() {
            "none".to_string()
        } else {
            sanitize(&intent_raw)
        };
        let (state, detail) = lock_state(&lock_file, &lock_dir);
        if state == "free" {
            blockers.push("lock_not_held".to_string());
        } else if state == "unknown" {
            blockers.push("lock_state_unknown".to_string());
        }
        lock_val = state;
        lock_detail = detail;
        let mut baseline_pids = args.baseline_pid.clone();
        let env_baseline = std::env::var("MEM_POLICY_BASELINE_PIDS").unwrap_or_default();
        if !env_baseline.is_empty() {
            for token in env_baseline.split(',') {
                let token = token.trim();
                if !token.is_empty() && token.chars().all(|ch| ch.is_ascii_digit()) {
                    if let Ok(pid) = token.parse::<i64>() {
                        baseline_pids.push(pid);
                    }
                }
            }
        }
        let mut exclude: BTreeSet<i64> = BTreeSet::new();
        exclude.insert(std::process::id() as i64);
        for pid in &args.exclude_pid {
            exclude.insert(*pid);
        }
        let (competitors, baseline_info, scan_err) = scan_competitors(
            &proc_dir,
            args.heavy_threshold_bytes,
            &exclude,
            &baseline_pids,
        );
        heavy_competitors = competitors;
        if let Some(error) = scan_err {
            if error.starts_with("baseline_pid_missing:") {
                blockers.push("baseline_pid_missing".to_string());
            } else {
                blockers.push(error);
            }
        }
        if !heavy_competitors.is_empty() {
            blockers.push("heavy_competitors".to_string());
            heavy_pids_text = heavy_competitors
                .iter()
                .take(12)
                .map(|(pid, comm, metric_kb, _)| format!("{pid}:{}:{metric_kb}", sanitize(comm)))
                .collect::<Vec<_>>()
                .join(",");
            if heavy_competitors.len() > 12 {
                heavy_pids_text.push_str(&format!(",+{}_more", heavy_competitors.len() - 12));
            }
        }
        if !baseline_info.is_empty() {
            baseline_pids_text = baseline_info
                .iter()
                .map(|(pid, comm, metric_kb, _)| format!("{pid}:{}:{metric_kb}", sanitize(comm)))
                .collect::<Vec<_>>()
                .join(",");
        }
    }
    let swap_state_text = if swap_err.is_some() {
        "unknown".to_string()
    } else if swap_active == Some(true) {
        "yes".to_string()
    } else {
        "no".to_string()
    };
    let swap_devices_text = if swap_devices.is_empty() {
        "none".to_string()
    } else {
        swap_devices.join(",")
    };
    let cg_get = |key: &str| {
        cg_info
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| "unknown".to_string())
    };
    let psi_some = if psi.is_empty() {
        "unavailable".to_string()
    } else {
        fmt_fixed(psi.get("some").copied().unwrap_or(0.0), 2)
    };
    let psi_full = if psi.is_empty() {
        "unavailable".to_string()
    } else {
        fmt_fixed(psi.get("full").copied().unwrap_or(0.0), 2)
    };
    let available_kib = match available_kb {
        Some(value) => value.to_string(),
        None => "unknown".to_string(),
    };
    let fields = vec![
        ("policy".to_string(), policy.to_string()),
        (
            "exclusive_host".to_string(),
            if exclusive { "1" } else { "0" }.to_string(),
        ),
        ("cap_bytes".to_string(), cap_bytes.to_string()),
        ("cap_kb".to_string(), args.cap_kb.to_string()),
        ("available_bytes".to_string(), available_bytes.to_string()),
        ("available_kib".to_string(), available_kib),
        (
            "available_gib".to_string(),
            fmt_fixed(available_bytes as f64 / GIB as f64, 3),
        ),
        ("reserve_bytes".to_string(), reserve_bytes.to_string()),
        ("reserve_kb".to_string(), reserve_kb.to_string()),
        ("margin_bytes".to_string(), margin_bytes.to_string()),
        ("margin_kb".to_string(), margin_kb.to_string()),
        (
            "required_available_bytes".to_string(),
            required_bytes.to_string(),
        ),
        (
            "required_available_kb".to_string(),
            (required_bytes / KIB).to_string(),
        ),
        ("max_safe_cap_bytes".to_string(), max_safe_bytes.to_string()),
        ("max_safe_cap_gb".to_string(), max_safe_cap_gb.to_string()),
        ("psi_some_avg10".to_string(), psi_some),
        ("psi_full_avg10".to_string(), psi_full),
        ("psi_full_max".to_string(), fmt_fixed(args.psi_full_max, 2)),
        ("psi_some_max".to_string(), fmt_fixed(args.psi_some_max, 2)),
        ("psi_state".to_string(), psi_state.to_string()),
        ("cgroup_v2".to_string(), cg_get("mount")),
        ("cgroup_memory_controller".to_string(), cg_get("controller")),
        ("cgroup_path".to_string(), cg_get("path")),
        ("cgroup_current_bytes".to_string(), cg_get("current_bytes")),
        ("cgroup_effective_max".to_string(), cg_get("effective_max")),
        ("containment".to_string(), containment.to_string()),
        ("swap_active".to_string(), swap_state_text),
        ("swap_devices".to_string(), swap_devices_text),
        ("lock_state".to_string(), lock_val),
        ("lock_detail".to_string(), lock_detail),
        (
            "heavy_threshold_bytes".to_string(),
            args.heavy_threshold_bytes.to_string(),
        ),
        (
            "heavy_competitors".to_string(),
            heavy_competitors.len().to_string(),
        ),
        ("heavy_pids".to_string(), heavy_pids_text),
        ("baseline_pids".to_string(), baseline_pids_text),
        ("exclusive_intent".to_string(), intent_text),
    ];
    Ok(Evaluation { fields, blockers })
}

pub fn format_line(fields: &[(String, String)], blockers: &[String]) -> String {
    let verdict = if blockers.is_empty() {
        "allow"
    } else {
        "refuse"
    };
    let reason = blockers.first().map(String::as_str).unwrap_or("ok");
    let blockers_text = if blockers.is_empty() {
        "none".to_string()
    } else {
        blockers.join(",")
    };
    let order = [
        "policy",
        "exclusive_host",
        "cap_bytes",
        "cap_kb",
        "available_bytes",
        "available_kib",
        "available_gib",
        "reserve_bytes",
        "reserve_kb",
        "margin_bytes",
        "margin_kb",
        "required_available_bytes",
        "required_available_kb",
        "max_safe_cap_bytes",
        "max_safe_cap_gb",
        "psi_some_avg10",
        "psi_full_avg10",
        "psi_full_max",
        "psi_some_max",
        "psi_state",
        "cgroup_v2",
        "cgroup_memory_controller",
        "cgroup_path",
        "cgroup_current_bytes",
        "cgroup_effective_max",
        "containment",
        "swap_active",
        "swap_devices",
        "lock_state",
        "lock_detail",
        "heavy_threshold_bytes",
        "heavy_competitors",
        "heavy_pids",
        "baseline_pids",
        "exclusive_intent",
    ];
    let value_for = |key: &str| -> String {
        match key {
            "verdict" => verdict.to_string(),
            "reason" => reason.to_string(),
            "blockers" => blockers_text.clone(),
            other => fields
                .iter()
                .find(|(name, _)| name == other)
                .map(|(_, value)| value.clone())
                .unwrap_or_default(),
        }
    };
    let mut parts: Vec<String> = Vec::new();
    for key in order {
        parts.push(format!("{key}={}", value_for(key)));
    }
    parts.push(format!("verdict={verdict}"));
    parts.push(format!("reason={reason}"));
    parts.push(format!("blockers={blockers_text}"));
    format!("mem_policy: {}", parts.join(" "))
}

fn parse_cli(argv: &[String]) -> Result<EvalArgs, String> {
    let mut command: Option<String> = None;
    let mut args = EvalArgs {
        command: String::new(),
        policy: "reserve".to_string(),
        cap_kb: 0,
        reserve_kb: None,
        margin_kb: None,
        exclusive_host: false,
        exclusive_intent: String::new(),
        baseline_pid: Vec::new(),
        exclude_pid: Vec::new(),
        cgroup_only: false,
        psi_full_max: DEFAULT_PSI_FULL_MAX,
        psi_some_max: DEFAULT_PSI_SOME_MAX,
        heavy_threshold_bytes: DEFAULT_HEAVY_BYTES,
        meminfo: None,
        pressure: None,
        swaps: None,
        self_cgroup: None,
        mounts: None,
        cgroup_root: None,
        proc: None,
        lock_file: None,
        lock_dir: None,
    };
    let mut cap_set = false;
    let flags: &[&str] = &["--exclusive-host", "--cgroup-only"];
    let value_opts: &[&str] = &[
        "--policy",
        "--cap-kb",
        "--reserve-kb",
        "--margin-kb",
        "--exclusive-intent",
        "--baseline-pid",
        "--exclude-pid",
        "--psi-full-max",
        "--psi-some-max",
        "--heavy-threshold-bytes",
        "--meminfo",
        "--pressure",
        "--swaps",
        "--self-cgroup",
        "--mounts",
        "--cgroup-root",
        "--proc",
        "--lock-file",
        "--lock-dir",
    ];
    let mut i = 0;
    while i < argv.len() {
        let raw = argv[i].as_str();
        if raw == "-h" || raw == "--help" {
            return Err("__HELP__".to_string());
        }
        if raw.starts_with("--") {
            let (name, inline) = match raw.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (raw, None),
            };
            if flags.contains(&name) {
                if inline.is_some() {
                    return Err(format!("{name}: ignored explicit argument"));
                }
                match name {
                    "--exclusive-host" => args.exclusive_host = true,
                    "--cgroup-only" => args.cgroup_only = true,
                    _ => {}
                }
                i += 1;
                continue;
            }
            if !value_opts.contains(&name) {
                return Err(format!("unrecognized arguments: {raw}"));
            }
            let value = match inline {
                Some(value) => {
                    i += 1;
                    value
                }
                None => {
                    if i + 1 >= argv.len() {
                        return Err(format!("argument {name}: expected one argument"));
                    }
                    let value = argv[i + 1].clone();
                    i += 2;
                    value
                }
            };
            let parse_int = |label: &str| -> Result<i64, String> {
                value
                    .parse::<i64>()
                    .map_err(|_| format!("argument {label}: invalid int value: '{value}'"))
            };
            let parse_float = |label: &str| -> Result<f64, String> {
                value
                    .parse::<f64>()
                    .map_err(|_| format!("argument {label}: invalid float value: '{value}'"))
            };
            match name {
                "--policy" => {
                    if value != "reserve" {
                        return Err(format!(
                            "argument --policy: invalid choice: '{value}' (choose from 'reserve')"
                        ));
                    }
                    args.policy = value;
                }
                "--cap-kb" => {
                    args.cap_kb = parse_int("--cap-kb")?;
                    cap_set = true;
                }
                "--reserve-kb" => args.reserve_kb = Some(parse_int("--reserve-kb")?),
                "--margin-kb" => args.margin_kb = Some(parse_int("--margin-kb")?),
                "--exclusive-intent" => args.exclusive_intent = value,
                "--baseline-pid" => args.baseline_pid.push(parse_int("--baseline-pid")?),
                "--exclude-pid" => args.exclude_pid.push(parse_int("--exclude-pid")?),
                "--psi-full-max" => args.psi_full_max = parse_float("--psi-full-max")?,
                "--psi-some-max" => args.psi_some_max = parse_float("--psi-some-max")?,
                "--heavy-threshold-bytes" => {
                    args.heavy_threshold_bytes = parse_int("--heavy-threshold-bytes")?
                }
                "--meminfo" => args.meminfo = Some(value),
                "--pressure" => args.pressure = Some(value),
                "--swaps" => args.swaps = Some(value),
                "--self-cgroup" => args.self_cgroup = Some(value),
                "--mounts" => args.mounts = Some(value),
                "--cgroup-root" => args.cgroup_root = Some(value),
                "--proc" => args.proc = Some(value),
                "--lock-file" => args.lock_file = Some(value),
                "--lock-dir" => args.lock_dir = Some(value),
                _ => {}
            }
        } else {
            if command.is_none() {
                if !matches!(raw, "check" | "audit") {
                    return Err(format!(
                        "argument command: invalid choice: '{raw}' (choose from 'check', 'audit')"
                    ));
                }
                command = Some(raw.to_string());
            } else {
                return Err(format!("unrecognized arguments: {raw}"));
            }
            i += 1;
        }
    }
    let Some(command) = command else {
        return Err("the following arguments are required: command".to_string());
    };
    if !cap_set {
        return Err("the following arguments are required: --cap-kb".to_string());
    }
    args.command = command;
    Ok(args)
}

pub fn run(argv: &[String]) -> i32 {
    let args = match parse_cli(argv) {
        Ok(args) => args,
        Err(error) => {
            if error == "__HELP__" {
                println!("usage: mem_policy {{check,audit}} --cap-kb INT [--policy reserve] [--reserve-kb INT] [--margin-kb INT] [--exclusive-host --exclusive-intent TEXT] [--cgroup-only] ...");
                return 0;
            }
            eprintln!("mem_policy: error: {error}");
            return 2;
        }
    };
    let evaluation = match evaluate(&args) {
        Ok(evaluation) => evaluation,
        Err(error) => {
            eprintln!("mem_policy.py: {error}");
            return 2;
        }
    };
    println!("{}", format_line(&evaluation.fields, &evaluation.blockers));
    if args.command == "check" {
        if !evaluation.blockers.is_empty() {
            eprintln!(
                "mem_policy: REFUSE: reason={} blockers={} (see line above; refusing to launch)",
                evaluation.blockers[0],
                evaluation.blockers.join(",")
            );
            return 3;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_meminfo_and_pressure() {
        let dir = std::env::temp_dir().join(format!("mem_policy_unit_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let meminfo = dir.join("meminfo");
        fs::write(
            &meminfo,
            "MemTotal:       1000 kB\nMemAvailable:    500 kB\nSwapTotal:         0 kB\n",
        )
        .unwrap();
        let (values, err) = parse_meminfo(&meminfo);
        assert!(err.is_none());
        assert_eq!(values.get("MemAvailable"), Some(&500));
        let pressure = dir.join("pressure");
        fs::write(
            &pressure,
            "some avg10=1.25 avg60=0.00 avg300=0.00 total=0\nfull avg10=0.25 avg60=0.00 avg300=0.00 total=0\n",
        )
        .unwrap();
        let (psi, err) = parse_pressure(&pressure);
        assert!(err.is_none());
        assert_eq!(psi.get("some"), Some(&1.25));
        assert_eq!(psi.get("full"), Some(&0.25));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitize_matches_python_shape() {
        assert_eq!(sanitize("  a b/c  "), "a_b_c");
        assert_eq!(sanitize(""), "none");
    }
}

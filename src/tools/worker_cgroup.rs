//! Per-worker cgroup v2 memory isolation planning and host validation
//! (T11.136.9).
//!
//! The sealed-clean fork server gives every child its own cgroup v2 directory
//! with `memory.max` and `memory.swap.max=0` (fail-closed).  This module holds
//! the pure host-delegation planner, the per-job memory-budget arithmetic and
//! the Rust-side preflight that refuses before a server is launched when the
//! host has no writable delegated cgroup hierarchy with the memory controller.
//! **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostCgroup {
    pub mount_root: PathBuf,
    pub self_cgroup: String,
    pub self_dir: PathBuf,
    pub delegated_parent: Option<PathBuf>,
    pub blockers: Vec<String>,
}

impl HostCgroup {
    pub fn ok(&self) -> bool {
        self.blockers.is_empty() && self.delegated_parent.is_some()
    }
}

fn read_trim(path: &Path) -> Result<String, String> {
    fs::read_to_string(path)
        .map(|text| text.trim().to_string())
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Parse the unified cgroup v2 path from `/proc/self/cgroup` text.
pub fn parse_self_cgroup_v2(text: &str) -> Option<String> {
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("0::") {
            let path = rest.trim();
            if path.starts_with('/') {
                return Some(path.to_string());
            }
        }
    }
    None
}

fn unescape_mountinfo(token: &str) -> String {
    let bytes = token.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() {
            let digits = [bytes[i + 1], bytes[i + 2], bytes[i + 3]];
            if digits.iter().all(|b| (b'0'..=b'7').contains(b)) {
                let value = (digits[0] - b'0') * 64 + (digits[1] - b'0') * 8 + (digits[2] - b'0');
                out.push(value as char);
                i += 4;
                continue;
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// Parse the cgroup2 mount point from `/proc/self/mountinfo` text.
pub fn parse_cgroup2_mount(text: &str) -> Option<PathBuf> {
    for line in text.lines() {
        let Some((left, right)) = line.split_once(" - ") else {
            continue;
        };
        let right_fields: Vec<&str> = right.split_whitespace().collect();
        if right_fields.first().copied() != Some("cgroup2") {
            continue;
        }
        let left_fields: Vec<&str> = left.split_whitespace().collect();
        if left_fields.len() > 4 {
            return Some(PathBuf::from(unescape_mountinfo(left_fields[4])));
        }
    }
    None
}

/// Ancestor cgroup directories from the self cgroup up to the mount root
/// (deepest first).  Each candidate must be able to host a child cgroup.
pub fn candidate_parent_dirs(mount_root: &Path, self_cgroup: &str) -> Vec<PathBuf> {
    let mut parts: Vec<&str> = self_cgroup
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let mut out = Vec::new();
    loop {
        let mut dir = mount_root.to_path_buf();
        for part in &parts {
            dir.push(part);
        }
        out.push(dir);
        if parts.is_empty() {
            break;
        }
        parts.pop();
    }
    out
}

fn current_uid() -> u32 {
    unsafe { libc_geteuid() }
}

extern "C" {
    #[link_name = "geteuid"]
    fn libc_geteuid() -> u32;
}

fn has_word(text: &str, word: &str) -> bool {
    text.split_whitespace().any(|token| token == word)
}

fn dir_writable_by(dir: &Path, uid: u32) -> Result<(), String> {
    let meta = fs::metadata(dir).map_err(|error| format!("metadata: {error}"))?;
    if !meta.is_dir() {
        return Err("not-a-directory".to_string());
    }
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::fs::PermissionsExt;
    let mode = meta.permissions().mode();
    if meta.uid() == uid && mode & 0o300 == 0o300 {
        return Ok(());
    }
    Err("not-writable-by-current-user".to_string())
}

/// Check one candidate cgroup directory.  The parent must expose the memory
/// controller and have it delegated to children (`cgroup.subtree_control`), be
/// writable by the current user, and expose the swap controller files.
pub fn check_parent_dir(dir: &Path, uid: u32) -> Result<(), String> {
    let controllers = read_trim(&dir.join("cgroup.controllers"))
        .map_err(|_| "controllers-unreadable".to_string())?;
    if !has_word(&controllers, "memory") {
        return Err("memory-controller-not-available".to_string());
    }
    let subtree = read_trim(&dir.join("cgroup.subtree_control"))
        .map_err(|_| "subtree-control-unreadable".to_string())?;
    if !has_word(&subtree, "memory") {
        return Err("memory-not-delegated-in-subtree-control".to_string());
    }
    dir_writable_by(dir, uid).map_err(|reason| format!("parent-not-writable:{reason}"))?;
    if !dir.join("memory.swap.max").is_file() {
        return Err("memory-swap-max-missing-on-parent".to_string());
    }
    Ok(())
}

/// Decide the delegated parent from host text inputs.  Never writes to the
/// filesystem; fake roots can be used in tests.
pub fn analyze_host_with(
    mount_root: &Path,
    proc_cgroup_text: &str,
    proc_mountinfo_text: &str,
    uid: u32,
) -> HostCgroup {
    let mut blockers: Vec<String> = Vec::new();
    let resolved_root = parse_cgroup2_mount(proc_mountinfo_text).unwrap_or_else(|| {
        blockers.push("cgroup2-mount-missing".to_string());
        mount_root.to_path_buf()
    });
    let Some(self_cgroup) = parse_self_cgroup_v2(proc_cgroup_text) else {
        blockers.push("cgroup-v2-self-path-missing".to_string());
        return HostCgroup {
            mount_root: resolved_root.clone(),
            self_cgroup: String::new(),
            self_dir: resolved_root,
            delegated_parent: None,
            blockers,
        };
    };
    let self_dir = resolved_root.join(self_cgroup.trim_start_matches('/'));
    let mut delegated_parent = None;
    let mut candidate_blockers = Vec::new();
    for dir in candidate_parent_dirs(&resolved_root, &self_cgroup) {
        match check_parent_dir(&dir, uid) {
            Ok(()) => {
                delegated_parent = Some(dir);
                break;
            }
            Err(reason) => {
                candidate_blockers.push(format!("{}:{reason}", dir.display()));
            }
        }
    }
    if delegated_parent.is_none() && candidate_blockers.is_empty() {
        blockers.push("cgroup-v2-no-candidate-parent".to_string());
    }
    if delegated_parent.is_none() {
        for reason in &candidate_blockers {
            blockers.push(format!("delegated-parent-unavailable:{reason}"));
        }
    }
    HostCgroup {
        mount_root: resolved_root,
        self_cgroup,
        self_dir,
        delegated_parent,
        blockers,
    }
}

/// Read the live host's `/proc/self/cgroup`, `/proc/self/mountinfo` and cgroup
/// root.  Pure planning only; use [`probe_delegated_parent`] to also verify a
/// probe cgroup can be created and its controller files written.
pub fn analyze_host() -> HostCgroup {
    let proc_cgroup = fs::read_to_string("/proc/self/cgroup").unwrap_or_default();
    let proc_mountinfo = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    analyze_host_with(
        Path::new("/sys/fs/cgroup"),
        &proc_cgroup,
        &proc_mountinfo,
        current_uid(),
    )
}

/// Create a temporary probe cgroup under the delegated parent, verify
/// `memory.max` and `memory.swap.max` exist and are writable, and remove it.
/// Any failure is fail-closed (`Err`) with the exact blocker list.
pub fn probe_delegated_parent() -> Result<HostCgroup, String> {
    let host = analyze_host();
    let Some(parent) = host.delegated_parent.clone() else {
        let detail = if host.blockers.is_empty() {
            "no-delegated-parent".to_string()
        } else {
            host.blockers.join(",")
        };
        return Err(format!("cgroup-v2-unavailable:{detail}"));
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let probe = parent.join(format!(
        "tekmerion-worker-probe-{}-{now}",
        std::process::id()
    ));
    fs::create_dir(&probe).map_err(|error| {
        format!(
            "cgroup-v2-unavailable:cannot-create-probe:{}:{error}",
            probe.display()
        )
    })?;
    let result = (|| -> Result<(), String> {
        for name in ["memory.max", "memory.swap.max"] {
            let path = probe.join(name);
            if !path.is_file() {
                return Err(format!("controller-file-missing:{name}"));
            }
            let value = fs::read_to_string(&path)
                .map_err(|error| format!("controller-file-unreadable:{name}:{error}"))?;
            let trimmed = value.trim();
            let write_value = if trimmed.is_empty() { "max" } else { trimmed };
            fs::write(&path, format!("{write_value}\n"))
                .map_err(|error| format!("controller-file-unwritable:{name}:{error}"))?;
        }
        Ok(())
    })();
    let _ = fs::remove_dir(&probe);
    match result {
        Ok(()) => Ok(host),
        Err(reason) => Err(format!("cgroup-v2-unavailable:probe:{reason}")),
    }
}

/// Effective per-job memory limit in MiB.  `None` uses the worker default;
/// explicit requests must be positive and fit the aggregate budget.
pub fn validate_job_memory_mb(
    requested_mb: Option<i64>,
    per_worker_mb: i64,
    budget_mb: i64,
) -> Result<i64, String> {
    if per_worker_mb <= 0 {
        return Err(format!("invalid-per-worker-memory-mb:{per_worker_mb}"));
    }
    if budget_mb <= 0 {
        return Err(format!("invalid-memory-budget-mb:{budget_mb}"));
    }
    let effective = match requested_mb {
        None => per_worker_mb,
        Some(value) if value <= 0 => {
            return Err(format!("invalid-job-memory-mb:{value}"));
        }
        Some(value) => value,
    };
    if effective > budget_mb {
        return Err(format!(
            "job-memory-over-budget:requested_mb={effective}:budget_mb={budget_mb}"
        ));
    }
    Ok(effective)
}

/// Whether the next job fits both the worker count and the aggregate budget.
/// A job with a larger per-job cap therefore reduces effective concurrency
/// instead of exceeding the aggregate budget.
pub fn batch_slot_available(
    active_workers: i64,
    active_memory_mb: i64,
    next_memory_mb: i64,
    max_workers: i64,
    budget_mb: i64,
) -> bool {
    active_workers < max_workers && active_memory_mb.saturating_add(next_memory_mb) <= budget_mb
}

/// Convert a MiB limit to bytes, rejecting overflow/non-positive values.
pub fn memory_mb_to_bytes(mb: i64) -> Result<i64, String> {
    if mb <= 0 {
        return Err(format!("invalid-memory-mb:{mb}"));
    }
    let bytes = mb
        .checked_mul(1024 * 1024)
        .ok_or_else(|| format!("memory-mb-overflow:{mb}"))?;
    if bytes <= 0 {
        return Err(format!("memory-mb-overflow:{mb}"));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn fake_root(tag: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-worker-cgroup-{tag}-{}-{now}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_cgroup_dir(path: &Path, controllers: &str, subtree: &str, with_swap: bool) {
        fs::create_dir_all(path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(path.join("cgroup.controllers"), format!("{controllers}\n")).unwrap();
        fs::write(path.join("cgroup.subtree_control"), format!("{subtree}\n")).unwrap();
        fs::write(path.join("memory.max"), "max\n").unwrap();
        if with_swap {
            fs::write(path.join("memory.swap.max"), "max\n").unwrap();
        }
    }

    #[test]
    fn parses_proc_texts() {
        assert_eq!(
            parse_self_cgroup_v2("1:net_cls:/\n0::/user.slice/x.service\n"),
            Some("/user.slice/x.service".to_string())
        );
        assert_eq!(parse_self_cgroup_v2("1:name:/\n"), None);
        let mountinfo = "30 1 0:26 / /sys/fs/cgroup rw,nosuid - cgroup2 cgroup2 rw\n";
        assert_eq!(
            parse_cgroup2_mount(mountinfo),
            Some(PathBuf::from("/sys/fs/cgroup"))
        );
        assert_eq!(
            parse_cgroup2_mount("30 1 0:26 / /tmp rw - tmpfs tmpfs rw\n"),
            None
        );
    }

    #[test]
    fn selects_nearest_delegated_writable_parent() {
        let root = fake_root("select");
        let leaf = root.join("user.slice/user-1000.slice/app.slice/app.scope");
        let parent = root.join("user.slice/user-1000.slice/app.slice");
        make_cgroup_dir(&leaf, "memory pids", "", true);
        make_cgroup_dir(&parent, "memory pids", "memory pids", true);
        let cg_text = "0::/user.slice/user-1000.slice/app.slice/app.scope\n";
        let info = format!("30 1 0:26 / {} rw - cgroup2 cgroup2 rw\n", root.display());
        let host = analyze_host_with(&root, cg_text, &info, current_uid());
        assert!(host.ok(), "blockers={:?}", host.blockers);
        assert_eq!(host.delegated_parent, Some(parent));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_swap_or_controller_fails_closed() {
        let root = fake_root("blockers");
        let parent = root.join("parent");
        let leaf = parent.join("leaf");
        make_cgroup_dir(&leaf, "memory pids", "", true);
        make_cgroup_dir(&parent, "memory pids", "memory pids", false);
        let cg_text = "0::/parent/leaf\n";
        let info = format!("30 1 0:26 / {} rw - cgroup2 cgroup2 rw\n", root.display());
        let host = analyze_host_with(&root, cg_text, &info, current_uid());
        assert!(!host.ok());
        assert!(host
            .blockers
            .iter()
            .any(|b| b.contains("memory-swap-max-missing-on-parent")));
        // No memory controller at all.
        fs::write(parent.join("cgroup.controllers"), "cpu pids\n").unwrap();
        let host = analyze_host_with(&root, cg_text, &info, current_uid());
        assert!(!host.ok());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn non_owner_parent_is_not_writable() {
        let root = fake_root("owner");
        let parent = root.join("parent");
        make_cgroup_dir(&parent, "memory pids", "memory pids", true);
        let cg_text = "0::/parent/child\n";
        let info = format!("30 1 0:26 / {} rw - cgroup2 cgroup2 rw\n", root.display());
        let host = analyze_host_with(&root, cg_text, &info, current_uid().wrapping_add(1));
        assert!(!host.ok());
        assert!(host
            .blockers
            .iter()
            .any(|b| b.contains("parent-not-writable")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn no_cgroup2_mount_and_missing_self_path_blockers() {
        let root = fake_root("mount");
        let host = analyze_host_with(&root, "0::/leaf\n", "", current_uid());
        assert!(host.blockers.iter().any(|b| b == "cgroup2-mount-missing"));
        let info = format!("30 1 0:26 / {} rw - cgroup2 cgroup2 rw\n", root.display());
        let host = analyze_host_with(&root, "1:name:/\n", &info, current_uid());
        assert!(host
            .blockers
            .iter()
            .any(|b| b == "cgroup-v2-self-path-missing"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn per_job_memory_budget_and_aggregate_scheduler() {
        assert_eq!(validate_job_memory_mb(None, 1024, 16384), Ok(1024));
        assert_eq!(validate_job_memory_mb(Some(2048), 1024, 16384), Ok(2048));
        assert!(validate_job_memory_mb(Some(0), 1024, 16384)
            .unwrap_err()
            .contains("invalid-job-memory-mb"));
        assert!(validate_job_memory_mb(Some(32768), 1024, 16384)
            .unwrap_err()
            .contains("job-memory-over-budget"));
        assert!(batch_slot_available(0, 0, 1024, 4, 16384));
        assert!(!batch_slot_available(4, 4096, 1024, 4, 16384));
        assert!(!batch_slot_available(0, 16000, 1024, 4, 16384));
        // A heavy job fits on an empty batch and blocks another heavy job.
        assert!(batch_slot_available(0, 0, 12288, 4, 16384));
        assert!(!batch_slot_available(1, 12288, 12288, 4, 16384));
        assert_eq!(memory_mb_to_bytes(1024), Ok(1024 * 1024 * 1024));
        assert!(memory_mb_to_bytes(0).is_err());
    }
}

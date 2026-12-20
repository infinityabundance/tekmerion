//! Native Rust port of `tools/proof_access.py` (T11.110.4 / T11.131.7e).
//!
//! Default-deny human-proof access with logged unlock. Locks the proof roots
//! under `.bench/s2n-bignum/<arch>/proofs` and `.bench/ml_files` to mode 000,
//! records the original modes in a git-ignored state manifest, and appends an
//! exposure record before any unlock. `status` derives `locked` only from
//! actual filesystem metadata and never reads proof file content.

use std::collections::BTreeSet;
use std::ffi::CString;
use std::fs;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::process::ExitStatusExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::py_json::{self, ParseOptions, J};

pub const STATE_SCHEMA: &str = "tekmerion.proof-access-state/v1";
pub const EXPOSURE_SCHEMA: &str = "tekmerion.proof-consultation/v1";
pub const STATUS_SCHEMA: &str = "tekmerion.proof-access-status/v1";
pub const DEFAULT_STATE_REL: &str = ".bench/proof-access-state.json";
pub const DEFAULT_LOG_REL: &str = "research/axis-a/proof-consultations.jsonl";

#[derive(Debug, Clone)]
pub struct ProofAccessError(pub String);

impl ProofAccessError {
    pub fn new(message: impl Into<String>) -> Self {
        ProofAccessError(message.into())
    }
}

impl std::fmt::Display for ProofAccessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn resolve_repo_dir(repo: &Path) -> Result<PathBuf, ProofAccessError> {
    fs::canonicalize(repo)
        .map_err(|error| ProofAccessError::new(format!("{}: {error}", repo.display())))
}

fn resolve_nonstrict(path: &Path) -> PathBuf {
    if let Ok(canonical) = fs::canonicalize(path) {
        return canonical;
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut existing = absolute.clone();
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    while !existing.exists() {
        match existing.file_name() {
            Some(name) => {
                suffix.push(name.to_os_string());
                if !existing.pop() {
                    break;
                }
            }
            None => break,
        }
    }
    let mut base = fs::canonicalize(&existing).unwrap_or(existing);
    for part in suffix.into_iter().rev() {
        base.push(part);
    }
    normalize_lexical(&base)
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn resolve_arg(repo: &Path, value: Option<&str>, default_rel: &str) -> PathBuf {
    match value {
        Some(value) if !value.is_empty() => {
            let path = Path::new(value);
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                repo.join(path)
            }
        }
        _ => repo.join(default_rel),
    }
}

pub fn label(repo: &Path, path: &Path) -> String {
    let repo_resolved = resolve_nonstrict(repo);
    let path_resolved = resolve_nonstrict(path);
    match path_resolved.strip_prefix(&repo_resolved) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

pub fn default_roots(repo: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let s2n = repo.join(".bench/s2n-bignum");
    if s2n.is_dir() {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = fs::read_dir(&s2n) {
            for entry in entries.flatten() {
                let path = entry.path().join("proofs");
                if path.is_dir() {
                    candidates.push(path);
                }
            }
        }
        candidates.sort();
        roots.extend(candidates);
    }
    let ml_files = repo.join(".bench/ml_files");
    if ml_files.is_dir() {
        roots.push(ml_files);
    }
    roots
}

pub fn mode_str(mode: u32) -> String {
    format!("{:04o}", mode & 0o7777)
}

fn os_mode(metadata: &fs::Metadata) -> u32 {
    metadata.permissions().mode() & 0o7777
}

fn kind_of(metadata: &fs::Metadata) -> &'static str {
    let ft = metadata.file_type();
    if ft.is_symlink() {
        "symlink"
    } else if ft.is_dir() {
        "dir"
    } else if ft.is_file() {
        "file"
    } else {
        "other"
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: String,
    pub kind: String,
    pub original_mode: String,
}

impl Entry {
    fn to_json(&self) -> J {
        J::obj(vec![
            ("path", J::str(self.path.clone())),
            ("kind", J::str(self.kind.clone())),
            ("original_mode", J::str(self.original_mode.clone())),
        ])
    }

    fn from_json(value: &J) -> Self {
        Entry {
            path: value.get("path").map(J::py_str).unwrap_or_default(),
            kind: value
                .get("kind")
                .and_then(J::as_str)
                .unwrap_or("other")
                .to_string(),
            original_mode: value
                .get("original_mode")
                .map(J::py_str)
                .unwrap_or_else(|| "0644".to_string()),
        }
    }
}

fn collect_entries(repo: &Path, root: &Path) -> Result<Vec<Entry>, ProofAccessError> {
    fn visit(repo: &Path, path: &Path, entries: &mut Vec<Entry>) -> Result<(), ProofAccessError> {
        let metadata = fs::symlink_metadata(path).map_err(|error| {
            ProofAccessError::new(format!("cannot lstat {}: {error}", path.display()))
        })?;
        let rel = label(repo, path);
        let kind = kind_of(&metadata);
        let original_mode = mode_str(os_mode(&metadata));
        entries.push(Entry {
            path: rel,
            kind: kind.to_string(),
            original_mode,
        });
        if kind == "dir" {
            let mut children: Vec<(std::ffi::OsString, PathBuf)> = Vec::new();
            let reader = fs::read_dir(path).map_err(|error| {
                ProofAccessError::new(format!("cannot read {}: {error}", path.display()))
            })?;
            for child in reader {
                let child = child.map_err(|error| {
                    ProofAccessError::new(format!("cannot read {}: {error}", path.display()))
                })?;
                children.push((child.file_name(), child.path()));
            }
            children.sort_by(|a, b| a.0.cmp(&b.0));
            for (_, child_path) in children {
                visit(repo, &child_path, entries)?;
            }
        }
        Ok(())
    }
    let mut entries = Vec::new();
    visit(repo, root, &mut entries)?;
    Ok(entries)
}

fn load_state(state_path: &Path) -> Result<Option<J>, ProofAccessError> {
    if !state_path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(state_path).map_err(|error| {
        ProofAccessError::new(format!(
            "proof-access state unreadable: {}: {error}",
            state_path.display()
        ))
    })?;
    let document = py_json::parse(&text, ParseOptions::relaxed()).map_err(|error| {
        ProofAccessError::new(format!(
            "proof-access state unreadable: {}: {error:?}",
            state_path.display()
        ))
    })?;
    if document.get("schema").and_then(J::as_str) != Some(STATE_SCHEMA) {
        let schema = document
            .get("schema")
            .map(J::py_repr)
            .unwrap_or_else(|| "None".into());
        return Err(ProofAccessError::new(format!(
            "proof-access state schema mismatch: {schema}"
        )));
    }
    match document.get("entries") {
        Some(J::Arr(_)) => {}
        _ => {
            return Err(ProofAccessError::new(
                "proof-access state has no entries list",
            ))
        }
    }
    Ok(Some(document))
}

fn write_text_fsync(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    file.flush()?;
    file.sync_all()?;
    Ok(())
}

fn save_state(state_path: &Path, document: &J) -> Result<(), ProofAccessError> {
    let parent = state_path.parent().unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(ProofAccessError::new(format!(
            "cannot write proof-access state, parent missing: {}",
            parent.display()
        )));
    }
    let tmp = parent.join(format!(
        ".{}.tmp.{}",
        state_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("state"),
        std::process::id()
    ));
    let text = format!("{}\n", document.dumps_pretty(2, true, true));
    let result = (|| -> Result<(), ProofAccessError> {
        write_text_fsync(&tmp, &text).map_err(|error| {
            ProofAccessError::new(format!(
                "cannot write proof-access state {}: {error}",
                state_path.display()
            ))
        })?;
        fs::rename(&tmp, state_path).map_err(|error| {
            ProofAccessError::new(format!(
                "cannot write proof-access state {}: {error}",
                state_path.display()
            ))
        })
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn chmod_path(path: &Path, mode: u32) -> std::io::Result<()> {
    // Use fchmodat with AT_SYMLINK_NOFOLLOW where supported; fall back to
    // lstat-verified chmod on platforms whose libc does not implement flags.
    let bytes = path.as_os_str().as_bytes();
    let c_path = CString::new(bytes)
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "NUL in path"))?;
    let rc = unsafe {
        libc::fchmodat(
            libc::AT_FDCWD,
            c_path.as_ptr(),
            mode as libc::mode_t,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if rc == 0 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    let unsupported = matches!(
        error.raw_os_error(),
        Some(libc::ENOTSUP) | Some(libc::EOPNOTSUPP) | Some(libc::EINVAL)
    );
    if unsupported {
        let metadata = fs::symlink_metadata(path)?;
        if metadata.file_type().is_symlink() {
            return Err(std::io::Error::from_raw_os_error(libc::EPERM));
        }
        let rc = unsafe { libc::chmod(c_path.as_ptr(), mode as libc::mode_t) };
        if rc == 0 {
            return Ok(());
        }
        return Err(std::io::Error::last_os_error());
    }
    Err(error)
}

fn path_parts_len(text: &str) -> usize {
    Path::new(text)
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .count()
}

fn path_under(entry_path: &str, prefix: &str) -> bool {
    let prefix = prefix.trim_end_matches('/');
    entry_path == prefix || entry_path.starts_with(&format!("{prefix}/"))
}

pub fn lock(
    repo: &Path,
    state_path: &Path,
    roots_arg: Option<&[PathBuf]>,
) -> Result<J, ProofAccessError> {
    let repo = resolve_repo_dir(repo)?;
    let defaulted;
    let roots: &[PathBuf] = match roots_arg {
        Some(roots) => roots,
        None => {
            defaulted = default_roots(&repo);
            &defaulted
        }
    };
    let existing = match load_state(state_path) {
        Ok(state) => state,
        Err(_) => None,
    };
    let existing_entries: Vec<J> = existing
        .as_ref()
        .and_then(|state| state.get("entries"))
        .and_then(J::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();

    let mut entries: Vec<J> = Vec::new();
    let mut root_records: Vec<J> = Vec::new();
    let mut newly_locked_roots: Vec<PathBuf> = Vec::new();
    let mut seen_paths: BTreeSet<String> = BTreeSet::new();
    for root in roots {
        let exists = root.exists();
        if !exists {
            root_records.push(J::obj(vec![
                ("path", J::str(label(&repo, root))),
                ("exists", J::bool(false)),
                ("status", J::str("missing")),
            ]));
            continue;
        }
        let metadata = fs::symlink_metadata(root).map_err(|error| {
            ProofAccessError::new(format!("cannot lstat {}: {error}", root.display()))
        })?;
        let mode = os_mode(&metadata);
        let rel_root = label(&repo, root);
        if mode == 0 {
            let mut reused: Vec<J> = Vec::new();
            for entry in &existing_entries {
                let entry_path = entry.get("path").and_then(J::as_str).unwrap_or("");
                if path_under(entry_path, &rel_root) && !seen_paths.contains(entry_path) {
                    reused.push(entry.clone());
                    seen_paths.insert(entry_path.to_string());
                }
            }
            if reused.is_empty() {
                reused.push(J::obj(vec![
                    ("path", J::str(rel_root.clone())),
                    ("kind", J::str("dir")),
                    ("original_mode", J::str("0755")),
                ]));
                seen_paths.insert(rel_root.clone());
            }
            entries.extend(reused);
            root_records.push(J::obj(vec![
                ("path", J::str(rel_root)),
                ("exists", J::bool(true)),
                ("status", J::str("already-locked")),
                ("mode", J::str("0000")),
            ]));
            continue;
        }
        let root_entries = collect_entries(&repo, root)?;
        for entry in root_entries {
            if seen_paths.contains(&entry.path) {
                continue;
            }
            seen_paths.insert(entry.path.clone());
            entries.push(entry.to_json());
        }
        newly_locked_roots.push(root.clone());
        root_records.push(J::obj(vec![
            ("path", J::str(rel_root)),
            ("exists", J::bool(true)),
            ("status", J::str("locking")),
            ("mode", J::str(mode_str(mode))),
        ]));
    }
    let parsed_entries: Vec<Entry> = entries.iter().map(Entry::from_json).collect();
    let count_kind = |kind: &str| parsed_entries.iter().filter(|e| e.kind == kind).count();
    let counts = J::obj(vec![
        ("files", J::int(count_kind("file") as i64)),
        ("dirs", J::int(count_kind("dir") as i64)),
        ("symlinks", J::int(count_kind("symlink") as i64)),
        ("other", J::int(count_kind("other") as i64)),
    ]);
    let state_document = J::obj(vec![
        ("schema", J::str(STATE_SCHEMA)),
        ("repo", J::str(repo.to_string_lossy().into_owned())),
        (
            "roots",
            J::arr(
                roots
                    .iter()
                    .map(|root| J::str(label(&repo, root)))
                    .collect(),
            ),
        ),
        ("entries", J::arr(entries.clone())),
        ("counts", counts.clone()),
        ("locked_mode", J::str("0000")),
    ]);
    save_state(state_path, &state_document)?;

    let file_entries: Vec<&Entry> = parsed_entries.iter().filter(|e| e.kind == "file").collect();
    let mut dir_entries: Vec<&Entry> = parsed_entries.iter().filter(|e| e.kind == "dir").collect();
    dir_entries.sort_by(|a, b| path_parts_len(&b.path).cmp(&path_parts_len(&a.path)));
    let locked_set: BTreeSet<String> = newly_locked_roots
        .iter()
        .map(|root| label(&repo, root))
        .collect();
    for entry in file_entries.into_iter().chain(dir_entries.into_iter()) {
        if !locked_set
            .iter()
            .any(|prefix| path_under(&entry.path, prefix))
        {
            continue;
        }
        let target = repo.join(&entry.path);
        match chmod_path(&target, 0) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(ProofAccessError::new(format!(
                    "failed to lock {}: {error}",
                    entry.path
                )))
            }
        }
    }
    for root in roots {
        if !root.exists() {
            continue;
        }
        let metadata = fs::symlink_metadata(root).map_err(|error| {
            ProofAccessError::new(format!("cannot lstat {}: {error}", root.display()))
        })?;
        let mode = os_mode(&metadata);
        if mode != 0 {
            return Err(ProofAccessError::new(format!(
                "lock verification failed for {}: mode {}",
                label(&repo, root),
                mode_str(mode)
            )));
        }
    }
    Ok(J::obj(vec![
        ("schema", J::str("tekmerion.proof-access-lock/v1")),
        ("repo", J::str(repo.to_string_lossy().into_owned())),
        ("state_file", J::str(label(&repo, state_path))),
        ("roots", J::arr(root_records)),
        ("counts", counts),
        ("locked", J::bool(true)),
    ]))
}

fn restore_defaults(_repo: &Path, roots: &[PathBuf]) -> Result<(), ProofAccessError> {
    fn walk(path: &Path) -> Result<(), ProofAccessError> {
        let metadata = fs::symlink_metadata(path).map_err(|error| {
            ProofAccessError::new(format!("failed to walk {}: {error}", path.display()))
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Ok(());
        }
        let mut dirs: Vec<PathBuf> = Vec::new();
        let mut files: Vec<PathBuf> = Vec::new();
        let reader = fs::read_dir(path).map_err(|error| {
            ProofAccessError::new(format!("failed to read {}: {error}", path.display()))
        })?;
        for entry in reader.flatten() {
            let child = entry.path();
            let child_meta = fs::symlink_metadata(&child).map_err(|error| {
                ProofAccessError::new(format!("failed to stat {}: {error}", child.display()))
            })?;
            if child_meta.file_type().is_symlink() {
                continue;
            }
            if child_meta.is_dir() {
                dirs.push(child);
            } else {
                files.push(child);
            }
        }
        dirs.sort();
        files.sort();
        for dir in dirs {
            let mode = 0o755;
            chmod_path(&dir, mode).map_err(|error| {
                ProofAccessError::new(format!(
                    "failed to restore directory {}: {error}",
                    dir.display()
                ))
            })?;
            walk(&dir)?;
        }
        for file in files {
            chmod_path(&file, 0o644).map_err(|error| {
                ProofAccessError::new(format!(
                    "failed to restore file {}: {error}",
                    file.display()
                ))
            })?;
        }
        Ok(())
    }
    for root in roots {
        if !root.exists() {
            continue;
        }
        chmod_path(root, 0o755).map_err(|error| {
            ProofAccessError::new(format!(
                "failed to restore directory {}: {error}",
                root.display()
            ))
        })?;
        walk(root)?;
    }
    Ok(())
}

fn parse_octal_mode(text: &str) -> Option<u32> {
    u32::from_str_radix(text.trim(), 8).ok()
}

pub fn unlock_internal(
    repo: &Path,
    state_path: &Path,
    roots: &[PathBuf],
) -> Result<(), ProofAccessError> {
    let repo = resolve_repo_dir(repo)?;
    let state = load_state(state_path)?;
    let Some(state) = state else {
        return restore_defaults(&repo, roots);
    };
    let entries: Vec<Entry> = state
        .get("entries")
        .and_then(J::as_arr)
        .map(|items| items.iter().map(Entry::from_json).collect())
        .unwrap_or_default();
    let mut dir_entries: Vec<&Entry> = entries.iter().filter(|entry| entry.kind == "dir").collect();
    dir_entries.sort_by_key(|entry| path_parts_len(&entry.path));
    let mut file_entries: Vec<&Entry> = entries
        .iter()
        .filter(|entry| entry.kind == "file")
        .collect();
    file_entries.sort_by(|a, b| a.path.cmp(&b.path));
    for entry in dir_entries {
        let target = repo.join(&entry.path);
        if !target.exists() && fs::symlink_metadata(&target).is_err() {
            continue;
        }
        let mode = match parse_octal_mode(&entry.original_mode) {
            Some(mode) => mode,
            None => {
                return Err(ProofAccessError::new(format!(
                    "failed to unlock directory {}: invalid mode {}",
                    entry.path, entry.original_mode
                )))
            }
        };
        chmod_path(&target, mode).map_err(|error| {
            ProofAccessError::new(format!(
                "failed to unlock directory {}: {error}",
                entry.path
            ))
        })?;
    }
    for entry in file_entries {
        let target = repo.join(&entry.path);
        if !target.exists() && fs::symlink_metadata(&target).is_err() {
            continue;
        }
        let mode = match parse_octal_mode(&entry.original_mode) {
            Some(mode) => mode,
            None => {
                return Err(ProofAccessError::new(format!(
                    "failed to unlock file {}: invalid mode {}",
                    entry.path, entry.original_mode
                )))
            }
        };
        chmod_path(&target, mode).map_err(|error| {
            ProofAccessError::new(format!("failed to unlock file {}: {error}", entry.path))
        })?;
    }
    Ok(())
}

pub fn git_head(repo: &Path) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "HEAD"])
        .output();
    match output {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if text.is_empty() {
                "unknown".to_string()
            } else {
                text
            }
        }
        _ => "unknown".to_string(),
    }
}

pub fn append_exposure(log_path: &Path, record: &J) -> Result<(), ProofAccessError> {
    let parent = log_path.parent().unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(ProofAccessError::new(format!(
            "refusing to unlock: exposure log directory missing: {}",
            parent.display()
        )));
    }
    let line = format!("{}\n", record.dumps_canonical(true));
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .map_err(|error| {
            ProofAccessError::new(format!(
                "refusing to unlock: cannot append exposure record {}: {error}",
                log_path.display()
            ))
        })?;
    file.write_all(line.as_bytes()).map_err(|error| {
        ProofAccessError::new(format!(
            "refusing to unlock: cannot append exposure record {}: {error}",
            log_path.display()
        ))
    })?;
    file.flush().map_err(|error| {
        ProofAccessError::new(format!(
            "refusing to unlock: cannot append exposure record {}: {error}",
            log_path.display()
        ))
    })?;
    file.sync_all().map_err(|error| {
        ProofAccessError::new(format!(
            "refusing to unlock: cannot append exposure record {}: {error}",
            log_path.display()
        ))
    })?;
    Ok(())
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn utc_timestamp_seconds() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86400);
    let rem = seconds.rem_euclid(86400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

pub fn build_exposure_record(
    repo: &Path,
    reason: &str,
    operator: &str,
    mode: &str,
    roots: &[PathBuf],
    command: Option<&[String]>,
) -> Result<J, ProofAccessError> {
    if reason.trim().is_empty() {
        return Err(ProofAccessError::new(
            "refusing to unlock: --reason is required and non-empty",
        ));
    }
    if operator.trim().is_empty() {
        return Err(ProofAccessError::new(
            "refusing to unlock: --operator is required and non-empty",
        ));
    }
    let repo_resolved = resolve_repo_dir(repo)?;
    let timestamp = utc_timestamp_seconds();
    let paths_opened: Vec<J> = roots
        .iter()
        .filter(|root| root.exists())
        .map(|root| J::str(label(&repo_resolved, root)))
        .collect();
    let command_value = match command {
        Some(command) if !command.is_empty() => {
            J::arr(command.iter().map(|part| J::str(part.clone())).collect())
        }
        _ => J::Null,
    };
    Ok(J::obj(vec![
        ("schema", J::str(EXPOSURE_SCHEMA)),
        ("timestamp_utc", J::str(timestamp)),
        ("git_head", J::str(git_head(&repo_resolved))),
        ("reason", J::str(reason.trim())),
        ("operator", J::str(operator.trim())),
        ("mode", J::str(mode)),
        (
            "root",
            J::str(repo_resolved.to_string_lossy().into_owned()),
        ),
        ("paths_opened", J::arr(paths_opened)),
        ("command", command_value),
        ("human_proof_access", J::bool(true)),
        (
            "note",
            J::str("No proof file content is recorded. Access was granted only after this record was appended."),
        ),
    ]))
}

pub struct UnlockRunOutcome {
    pub rc: i32,
    pub stderr: Vec<String>,
}

pub fn unlock_run(
    repo: &Path,
    state_path: &Path,
    log_path: &Path,
    reason: Option<&str>,
    operator: Option<&str>,
    command: &[String],
) -> Result<UnlockRunOutcome, ProofAccessError> {
    let repo = resolve_repo_dir(repo)?;
    if command.is_empty() {
        return Err(ProofAccessError::new(
            "refusing to unlock-run: no command given after --",
        ));
    }
    let roots = default_roots(&repo);
    let record = build_exposure_record(
        &repo,
        reason.unwrap_or(""),
        operator.unwrap_or(""),
        "unlock-run",
        &roots,
        Some(command),
    )?;
    append_exposure(log_path, &record)?;
    let mut rc = 0i32;
    let mut stderr = Vec::new();
    let mut unlock_error: Option<ProofAccessError> = None;
    if let Err(error) = unlock_internal(&repo, state_path, &roots) {
        unlock_error = Some(error);
    } else {
        match Command::new(&command[0]).args(&command[1..]).status() {
            Ok(status) => {
                rc = match status.code() {
                    Some(code) => code,
                    None => -status.signal().unwrap_or(1),
                };
            }
            Err(error) => {
                stderr.push(format!("proof_access: command failed to start: {error}"));
                rc = 127;
            }
        }
    }
    let relock_result = lock(&repo, state_path, Some(&roots));
    if let Err(error) = relock_result {
        stderr.push(format!("proof_access: CRITICAL re-lock failed: {error}"));
        if rc == 0 {
            rc = 1;
        }
    }
    if let Some(error) = unlock_error {
        return Err(error);
    }
    Ok(UnlockRunOutcome { rc, stderr })
}

pub fn unlock_persistent(
    repo: &Path,
    state_path: &Path,
    log_path: &Path,
    reason: Option<&str>,
    operator: Option<&str>,
) -> Result<(), ProofAccessError> {
    let repo = resolve_repo_dir(repo)?;
    let roots = default_roots(&repo);
    let record = build_exposure_record(
        &repo,
        reason.unwrap_or(""),
        operator.unwrap_or(""),
        "unlock",
        &roots,
        None,
    )?;
    append_exposure(log_path, &record)?;
    if let Err(error) = unlock_internal(&repo, state_path, &roots) {
        let _ = lock(&repo, state_path, Some(&roots));
        return Err(error);
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct WalkMetadata {
    pub files: Option<u64>,
    pub dirs: Option<u64>,
    pub symlinks: Option<u64>,
    pub other: Option<u64>,
    pub entries_all_locked: Option<bool>,
    pub reachable: bool,
}

fn walk_metadata(root: &Path) -> WalkMetadata {
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut symlinks = 0u64;
    let mut other = 0u64;
    let mut entries_all_locked = true;
    let mut reachable = true;
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(current) = stack.pop() {
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(_) => {
                reachable = false;
                break;
            }
        };
        let mode = os_mode(&metadata);
        if mode != 0 {
            entries_all_locked = false;
        }
        let ft = metadata.file_type();
        if ft.is_symlink() {
            symlinks += 1;
            continue;
        }
        if metadata.is_dir() {
            dirs += 1;
            let mut children: Vec<(std::ffi::OsString, PathBuf)> = Vec::new();
            let reader = match fs::read_dir(&current) {
                Ok(reader) => reader,
                Err(_) => {
                    reachable = false;
                    continue;
                }
            };
            for child in reader {
                match child {
                    Ok(child) => children.push((child.file_name(), child.path())),
                    Err(_) => {
                        reachable = false;
                        break;
                    }
                }
            }
            if !reachable {
                // Python continues the outer loop after marking unreachable.
            }
            children.sort_by(|a, b| a.0.cmp(&b.0));
            for (_, child) in children.into_iter().rev() {
                stack.push(child);
            }
        } else if metadata.is_file() {
            files += 1;
        } else {
            other += 1;
        }
    }
    if reachable {
        WalkMetadata {
            files: Some(files),
            dirs: Some(dirs),
            symlinks: Some(symlinks),
            other: Some(other),
            entries_all_locked: Some(entries_all_locked),
            reachable,
        }
    } else {
        WalkMetadata {
            files: None,
            dirs: None,
            symlinks: None,
            other: None,
            entries_all_locked: None,
            reachable,
        }
    }
}

fn opt_int(value: Option<u64>) -> J {
    match value {
        Some(value) => J::int(value as i64),
        None => J::Null,
    }
}

pub fn status(
    repo: &Path,
    state_path: &Path,
    roots_arg: Option<&[PathBuf]>,
) -> Result<J, ProofAccessError> {
    let repo = resolve_repo_dir(repo)?;
    let defaulted;
    let roots: &[PathBuf] = match roots_arg {
        Some(roots) => roots,
        None => {
            defaulted = default_roots(&repo);
            &defaulted
        }
    };
    let state = match load_state(state_path) {
        Ok(state) => state,
        Err(_) => None,
    };
    let entries: Vec<J> = state
        .as_ref()
        .and_then(|state| state.get("entries"))
        .and_then(J::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let mut roots_info: Vec<J> = Vec::new();
    let mut all_locked = true;
    let mut counts_known = true;
    let mut total_files = 0u64;
    let mut total_dirs = 0u64;
    for root in roots {
        let rel_root = label(&repo, root);
        let metadata = match fs::symlink_metadata(root) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                roots_info.push(J::obj(vec![
                    ("path", J::str(rel_root)),
                    ("exists", J::bool(false)),
                    ("locked", J::bool(false)),
                    ("mode", J::Null),
                    ("files", J::Null),
                    ("dirs", J::Null),
                    ("counts_source", J::str("missing")),
                    ("entries_all_locked", J::Null),
                ]));
                all_locked = false;
                counts_known = false;
                continue;
            }
            Err(error) => {
                return Err(ProofAccessError::new(format!(
                    "cannot lstat {}: {error}",
                    root.display()
                )))
            }
        };
        let mode = os_mode(&metadata);
        let locked = mode == 0;
        if !locked {
            all_locked = false;
        }
        let files: Option<u64>;
        let dirs: Option<u64>;
        let counts_source: &str;
        let entries_all_locked: Option<bool>;
        if locked {
            let matching: Vec<&J> = entries
                .iter()
                .filter(|entry| {
                    let path = entry.get("path").and_then(J::as_str).unwrap_or("");
                    path_under(path, &rel_root)
                })
                .collect();
            if !matching.is_empty() {
                let file_count = matching
                    .iter()
                    .filter(|entry| entry.get("kind").and_then(J::as_str) == Some("file"))
                    .count() as u64;
                let dir_count = matching
                    .iter()
                    .filter(|entry| entry.get("kind").and_then(J::as_str) == Some("dir"))
                    .count() as u64;
                files = Some(file_count);
                dirs = Some(dir_count);
                counts_source = "state-manifest-hint";
            } else {
                files = None;
                dirs = None;
                counts_source = "unknown-locked";
            }
            entries_all_locked = None;
        } else {
            let walk = walk_metadata(root);
            files = walk.files;
            dirs = walk.dirs;
            entries_all_locked = walk.entries_all_locked;
            counts_source = if walk.reachable {
                "metadata-walk"
            } else {
                "unknown-unreadable"
            };
        }
        match files {
            Some(count) => total_files += count,
            None => counts_known = false,
        }
        match dirs {
            Some(count) => total_dirs += count,
            None => counts_known = false,
        }
        roots_info.push(J::obj(vec![
            ("path", J::str(rel_root)),
            ("exists", J::bool(true)),
            ("locked", J::bool(locked)),
            ("mode", J::str(mode_str(mode))),
            ("files", opt_int(files)),
            ("dirs", opt_int(dirs)),
            ("counts_source", J::str(counts_source)),
            (
                "entries_all_locked",
                entries_all_locked.map(J::bool).unwrap_or(J::Null),
            ),
        ]));
    }
    let counts = J::obj(vec![
        (
            "files",
            if counts_known {
                J::int(total_files as i64)
            } else {
                J::Null
            },
        ),
        (
            "dirs",
            if counts_known {
                J::int(total_dirs as i64)
            } else {
                J::Null
            },
        ),
    ]);
    Ok(J::obj(vec![
        ("schema", J::str(STATUS_SCHEMA)),
        ("repo", J::str(repo.to_string_lossy().into_owned())),
        ("locked", J::bool(all_locked)),
        ("roots", J::arr(roots_info)),
        ("counts", counts),
        ("state_file", J::str(label(&repo, state_path))),
        ("state_manifest_used_for_locked", J::bool(false)),
        ("exposure_log", J::str(DEFAULT_LOG_REL)),
        ("content_read", J::bool(false)),
    ]))
}

fn default_repo_root() -> PathBuf {
    if let Ok(value) = std::env::var("TEKMERION_REPO_ROOT") {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if manifest.is_dir() {
        manifest
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut repo_arg = default_repo_root().to_string_lossy().into_owned();
    let mut state_arg: Option<String> = None;
    let mut log_arg: Option<String> = None;
    let mut index = 0usize;
    let mut action: Option<String> = None;
    while index < argv.len() {
        match argv[index].as_str() {
            "--repo" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("proof_access: error: argument --repo: expected one argument");
                    return 2;
                }
                repo_arg = argv[index].clone();
            }
            "--state" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("proof_access: error: argument --state: expected one argument");
                    return 2;
                }
                state_arg = Some(argv[index].clone());
            }
            "--log" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("proof_access: error: argument --log: expected one argument");
                    return 2;
                }
                log_arg = Some(argv[index].clone());
            }
            "-h" | "--help" => {
                println!("usage: proof_access [--repo DIR] [--state PATH] [--log PATH] {{lock,relock,status,unlock,unlock-run}} ...");
                return 0;
            }
            other if other.starts_with('-') => {
                eprintln!("proof_access: error: unrecognized arguments: {other}");
                return 2;
            }
            other => {
                action = Some(other.to_string());
                index += 1;
                break;
            }
        }
        index += 1;
    }
    let Some(action) = action else {
        eprintln!("proof_access: the following arguments are required: action");
        return 2;
    };
    let mut reason: Option<String> = None;
    let mut operator: Option<String> = None;
    let mut command: Vec<String> = Vec::new();
    if action == "unlock" || action == "unlock-run" {
        while index < argv.len() {
            match argv[index].as_str() {
                "--reason" => {
                    index += 1;
                    if index >= argv.len() {
                        eprintln!("proof_access: error: argument --reason: expected one argument");
                        return 2;
                    }
                    reason = Some(argv[index].clone());
                }
                "--operator" => {
                    index += 1;
                    if index >= argv.len() {
                        eprintln!(
                            "proof_access: error: argument --operator: expected one argument"
                        );
                        return 2;
                    }
                    operator = Some(argv[index].clone());
                }
                "--" if action == "unlock-run" => {
                    index += 1;
                    while index < argv.len() {
                        command.push(argv[index].clone());
                        index += 1;
                    }
                    break;
                }
                other if action == "unlock-run" => {
                    if other.starts_with('-') {
                        eprintln!("proof_access: error: unrecognized arguments: {other}");
                        return 2;
                    }
                    while index < argv.len() {
                        command.push(argv[index].clone());
                        index += 1;
                    }
                    break;
                }
                other => {
                    eprintln!("proof_access: error: unrecognized arguments: {other}");
                    return 2;
                }
            }
            index += 1;
        }
    } else if action != "lock" && action != "relock" && action != "status" {
        eprintln!("proof_access: error: argument action: invalid choice: {action}");
        return 2;
    } else if index < argv.len() {
        eprintln!(
            "proof_access: error: unrecognized arguments: {}",
            argv[index]
        );
        return 2;
    }

    let repo = resolve_nonstrict(Path::new(&repo_arg));
    let state_path = resolve_arg(&repo, state_arg.as_deref(), DEFAULT_STATE_REL);
    let log_path = resolve_arg(&repo, log_arg.as_deref(), DEFAULT_LOG_REL);

    let outcome: Result<i32, ProofAccessError> = match action.as_str() {
        "lock" | "relock" => lock(&repo, &state_path, None).map(|result| {
            let roots = result
                .get("roots")
                .and_then(J::as_arr)
                .map(|items| {
                    items
                        .iter()
                        .filter(|r| r.get("exists").and_then(J::as_bool).unwrap_or(false))
                        .count()
                })
                .unwrap_or(0);
            let counts = result.get("counts").cloned().unwrap_or(J::Null);
            let files = counts.get("files").and_then(J::as_i64).unwrap_or(0);
            let dirs = counts.get("dirs").and_then(J::as_i64).unwrap_or(0);
            let state = result
                .get("state_file")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            println!(
                "proof_access: locked roots={} files={} dirs={} state={}",
                roots, files, dirs, state
            );
            0
        }),
        "status" => status(&repo, &state_path, None).map(|document| {
            println!("{}", document.dumps_pretty(2, true, true));
            if document.get("locked").and_then(J::as_bool).unwrap_or(false) {
                0
            } else {
                1
            }
        }),
        "unlock" => unlock_persistent(
            &repo,
            &state_path,
            &log_path,
            reason.as_deref(),
            operator.as_deref(),
        )
        .map(|()| {
            println!("proof_access: unlocked; exposure record appended");
            0
        }),
        "unlock-run" => {
            if command.first().map(String::as_str) == Some("--") {
                command.remove(0);
            }
            unlock_run(
                &repo,
                &state_path,
                &log_path,
                reason.as_deref(),
                operator.as_deref(),
                &command,
            )
            .map(|outcome| {
                for line in outcome.stderr {
                    eprintln!("{line}");
                }
                outcome.rc
            })
        }
        _ => {
            eprintln!("proof_access: unknown action: {action}");
            Ok(2)
        }
    };
    match outcome {
        Ok(code) => code,
        Err(error) => {
            eprintln!("proof_access: {error}");
            2
        }
    }
}

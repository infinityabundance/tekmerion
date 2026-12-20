//! Atomic file I/O and deterministic directory scanning (T11.131.1).
//! **Not on the verdict path.**

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub const DEFAULT_EXCLUDES: &[&str] = &[".git", ".bench", "target", "__pycache__"];

/// Read a file's bytes with a clear path-bearing error message.
pub fn read_bytes(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

/// Read a UTF-8 file with a clear path-bearing error message.
pub fn read_string(path: &Path) -> Result<String, String> {
    let bytes = read_bytes(path)?;
    String::from_utf8(bytes).map_err(|error| format!("{} is not UTF-8: {error}", path.display()))
}

/// Atomically write `bytes` to `path`: write a sibling temporary file, fsync it,
/// then rename over the destination. Parent directories are created. The
/// temporary file is removed on failure.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("output");
    let temp = loop {
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let candidate = parent.join(format!(".{file_name}.tmp-{}-{counter}", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut handle) => {
                let result = (|| -> Result<(), String> {
                    handle.write_all(bytes).map_err(|error| {
                        format!("cannot write {}: {error}", candidate.display())
                    })?;
                    handle
                        .sync_all()
                        .map_err(|error| format!("cannot sync {}: {error}", candidate.display()))?;
                    Ok(())
                })();
                drop(handle);
                if let Err(error) = result {
                    let _ = fs::remove_file(&candidate);
                    return Err(error);
                }
                break candidate;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "cannot create temporary file in {}: {error}",
                    parent.display()
                ))
            }
        }
    };
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(format!("cannot replace {}: {error}", path.display()));
    }
    Ok(())
}

/// Write text atomically (UTF-8).
pub fn write_string_atomic(path: &Path, text: &str) -> Result<(), String> {
    write_atomic(path, text.as_bytes())
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    /// Directory names (at any depth) skipped wholesale.
    pub exclude_dirs: Vec<String>,
    /// Optional lowercase-sensitive extensions including dot, e.g. `.py`.
    pub extensions: Option<Vec<String>>,
    /// Skip symlinks entirely (default true) to avoid cycles and escapes.
    pub skip_symlinks: bool,
}

impl Default for ScanOptions {
    fn default() -> Self {
        ScanOptions {
            exclude_dirs: DEFAULT_EXCLUDES.iter().map(|s| (*s).to_string()).collect(),
            extensions: None,
            skip_symlinks: true,
        }
    }
}

/// Recursively scan `root` and return sorted repository-relative paths using
/// forward slashes. Deterministic: names are sorted at each directory and the
/// final list is sorted.
pub fn scan_files_sorted(root: &Path, options: &ScanOptions) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    scan_dir(root, root, options, &mut out)?;
    out.sort();
    out.dedup();
    Ok(out)
}

fn scan_dir(
    root: &Path,
    dir: &Path,
    options: &ScanOptions,
    out: &mut Vec<String>,
) -> Result<(), String> {
    let mut entries: Vec<fs::DirEntry> = fs::read_dir(dir)
        .map_err(|error| format!("cannot read directory {}: {error}", dir.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("cannot read directory {}: {error}", dir.display()))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let file_type = entry
            .file_type()
            .map_err(|error| format!("cannot stat {}: {error}", entry.path().display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if file_type.is_symlink() && options.skip_symlinks {
            continue;
        }
        if file_type.is_dir() {
            if options
                .exclude_dirs
                .iter()
                .any(|excluded| excluded == &name)
            {
                continue;
            }
            scan_dir(root, &entry.path(), options, out)?;
        } else if file_type.is_file() {
            if let Some(extensions) = &options.extensions {
                let matches = extensions.iter().any(|ext| name.ends_with(ext.as_str()));
                if !matches {
                    continue;
                }
            }
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .map_err(|_| format!("path {} is outside root", path.display()))?;
            out.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// Open a file for append/create, used by bounded journals.
pub fn open_append(path: &Path) -> Result<File, String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| format!("cannot open {} for append: {error}", path.display()))
}

/// Resolve `path` relative to `root` if it is relative, else return it as is.
pub fn resolve_against(root: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-fsutil-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn atomic_write_creates_parents_replaces_and_leaves_no_temp() {
        let root = fixture("atomic");
        let target = root.join("nested/dir/out.txt");
        write_string_atomic(&target, "first").unwrap();
        assert_eq!(read_string(&target).unwrap(), "first");
        write_string_atomic(&target, "second").unwrap();
        assert_eq!(read_string(&target).unwrap(), "second");
        let leftovers: Vec<_> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_is_sorted_and_excludes_and_filters() {
        let root = fixture("scan");
        for rel in [
            "b.py",
            "a/z.py",
            "a/y.rs",
            ".git/config.py",
            ".bench/x.py",
            "target/t.py",
            "nested/__pycache__/c.py",
        ] {
            let path = root.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"x").unwrap();
        }
        let options = ScanOptions {
            extensions: Some(vec![".py".to_string()]),
            ..ScanOptions::default()
        };
        let files = scan_files_sorted(&root, &options).unwrap();
        assert_eq!(files, vec!["a/z.py", "b.py"]);
        let all = scan_files_sorted(&root, &ScanOptions::default()).unwrap();
        assert_eq!(all, vec!["a/y.rs", "a/z.py", "b.py"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn read_errors_include_the_path() {
        let missing = Path::new("/nonexistent/tekmerion-test-file");
        let error = read_string(missing).unwrap_err();
        assert!(error.contains("nonexistent"));
    }
}

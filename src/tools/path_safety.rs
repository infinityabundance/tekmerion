//! Repository path confinement mirroring the reference API rules (T11.131.1).
//!
//! Inputs are repository-relative strings. Absolute paths, NUL bytes and `..`
//! components are refused before touching the filesystem. When the path exists,
//! canonicalisation must stay inside the canonical repository root so a
//! symlink escape is refused. **Not on the verdict path.**

use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathRefusal {
    Empty,
    NulByte,
    Absolute,
    ParentTraversal,
    Escape,
    Unreadable(String),
}

impl PathRefusal {
    pub fn reason(&self) -> &'static str {
        match self {
            PathRefusal::Empty => "empty",
            PathRefusal::NulByte => "nul-byte",
            PathRefusal::Absolute => "absolute-path",
            PathRefusal::ParentTraversal => "parent-traversal",
            PathRefusal::Escape => "outside-repository",
            PathRefusal::Unreadable(_) => "unreadable",
        }
    }
}

impl std::fmt::Display for PathRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PathRefusal::Empty => write!(f, "path is required"),
            PathRefusal::NulByte => write!(f, "path contains a NUL byte"),
            PathRefusal::Absolute => write!(f, "path must be repository-relative"),
            PathRefusal::ParentTraversal => write!(f, "path must not contain '..'"),
            PathRefusal::Escape => write!(f, "path escapes the repository root"),
            PathRefusal::Unreadable(error) => write!(f, "path cannot be resolved: {error}"),
        }
    }
}

/// Resolve the repository root itself (canonical directory).
pub fn resolve_repo_root(raw: &Path) -> Result<PathBuf, PathRefusal> {
    let canonical =
        fs::canonicalize(raw).map_err(|error| PathRefusal::Unreadable(error.to_string()))?;
    if !canonical.is_dir() {
        return Err(PathRefusal::Unreadable("not a directory".to_string()));
    }
    Ok(canonical)
}

/// Resolve `raw` inside `repo_root` under the reference API rules.
///
/// Non-existent paths are allowed (callers distinguish not-found); the
/// lexical checks still run and an existing symlinked ancestor inside the
/// repository is canonicalised and checked so it cannot point outside.
pub fn resolve_confined(repo_root: &Path, raw: &str) -> Result<PathBuf, PathRefusal> {
    if raw.trim().is_empty() {
        return Err(PathRefusal::Empty);
    }
    if raw.contains('\0') {
        return Err(PathRefusal::NulByte);
    }
    let candidate = Path::new(raw);
    if candidate.is_absolute() {
        return Err(PathRefusal::Absolute);
    }
    if candidate
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(PathRefusal::ParentTraversal);
    }
    let root =
        fs::canonicalize(repo_root).map_err(|error| PathRefusal::Unreadable(error.to_string()))?;
    let joined = root.join(candidate);
    match fs::canonicalize(&joined) {
        Ok(canonical) => {
            if !canonical.starts_with(&root) {
                return Err(PathRefusal::Escape);
            }
            Ok(canonical)
        }
        Err(_) => {
            // The leaf may not exist yet. Check the deepest existing ancestor
            // so a symlinked directory cannot redirect a new file outside.
            let mut ancestor = joined.as_path();
            while let Some(parent) = ancestor.parent() {
                if parent.exists() {
                    let canonical_parent = fs::canonicalize(parent)
                        .map_err(|error| PathRefusal::Unreadable(error.to_string()))?;
                    if !canonical_parent.starts_with(&root) {
                        return Err(PathRefusal::Escape);
                    }
                    break;
                }
                ancestor = parent;
            }
            Ok(joined)
        }
    }
}

/// Confine a path, then require that it is an existing regular file (not a
/// directory or symlink to a directory).
pub fn resolve_confined_file(repo_root: &Path, raw: &str) -> Result<PathBuf, PathRefusal> {
    let resolved = resolve_confined(repo_root, raw)?;
    if resolved.exists() && !resolved.is_file() {
        return Err(PathRefusal::Unreadable("not a regular file".to_string()));
    }
    Ok(resolved)
}

/// Render a path inside the repository as a forward-slash relative string.
/// Paths outside the root are returned lossily without panicking.
pub fn repo_relative(repo_root: &Path, path: &Path) -> String {
    let root = fs::canonicalize(repo_root).unwrap_or_else(|_| repo_root.to_path_buf());
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    canonical
        .strip_prefix(&root)
        .unwrap_or(&canonical)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Validate a single task-style identifier component: no separators or `..`.
pub fn validate_task_component(task: &str) -> Result<&str, PathRefusal> {
    let trimmed = task.trim();
    if trimmed.is_empty() {
        return Err(PathRefusal::Empty);
    }
    if trimmed.contains(['/', '\\']) || trimmed.contains("..") {
        return Err(PathRefusal::ParentTraversal);
    }
    Ok(trimmed)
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
            "tekmerion-path-safety-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn accepts_relative_paths_and_refuses_absolute_parent_nul() {
        let repo = fixture("basic");
        fs::write(repo.join("file.txt"), b"ok").unwrap();
        assert_eq!(
            resolve_confined(&repo, "file.txt").unwrap(),
            fs::canonicalize(repo.join("file.txt")).unwrap()
        );
        assert_eq!(
            resolve_confined(&repo, "sub/new.txt").unwrap(),
            fs::canonicalize(&repo).unwrap().join("sub/new.txt")
        );
        assert_eq!(
            resolve_confined(&repo, "/etc/passwd").unwrap_err(),
            PathRefusal::Absolute
        );
        assert_eq!(
            resolve_confined(&repo, "../outside").unwrap_err(),
            PathRefusal::ParentTraversal
        );
        assert_eq!(
            resolve_confined(&repo, "a/../b").unwrap_err(),
            PathRefusal::ParentTraversal
        );
        assert_eq!(
            resolve_confined(&repo, "a\0b").unwrap_err(),
            PathRefusal::NulByte
        );
        assert_eq!(
            resolve_confined(&repo, "   ").unwrap_err(),
            PathRefusal::Empty
        );
        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    #[cfg(unix)]
    fn refuses_symlink_escape_and_accepts_internal_symlink() {
        let repo = fixture("symlink");
        let outside = fixture("outside");
        fs::write(outside.join("secret.txt"), b"secret").unwrap();
        std::os::unix::fs::symlink(outside.join("secret.txt"), repo.join("escape.txt")).unwrap();
        fs::create_dir_all(repo.join("real")).unwrap();
        fs::write(repo.join("real/inner.txt"), b"inner").unwrap();
        std::os::unix::fs::symlink("real/inner.txt", repo.join("internal.txt")).unwrap();
        assert_eq!(
            resolve_confined(&repo, "escape.txt").unwrap_err(),
            PathRefusal::Escape
        );
        std::os::unix::fs::symlink(&outside, repo.join("escape-dir")).unwrap();
        assert_eq!(
            resolve_confined(&repo, "escape-dir/new.txt").unwrap_err(),
            PathRefusal::Escape
        );
        assert!(resolve_confined(&repo, "internal.txt").is_ok());
        let _ = fs::remove_dir_all(&repo);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn repo_relative_and_task_component() {
        let repo = fixture("relative");
        let file = repo.join("a/b.txt");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"x").unwrap();
        assert_eq!(repo_relative(&repo, &file), "a/b.txt");
        assert_eq!(
            validate_task_component("x86.bignum_madd.CORRECT").unwrap(),
            "x86.bignum_madd.CORRECT"
        );
        assert!(validate_task_component("a/b").is_err());
        assert!(validate_task_component("..").is_err());
        let _ = fs::remove_dir_all(&repo);
    }
}

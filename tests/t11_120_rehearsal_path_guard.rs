//! T11.120.3 tests: rehearsed-path equals run-path guard.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::rehearsal_path_guard as guard;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11120-path-{label}-{}-{serial}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn setup_repo(root: &Path) {
    fs::create_dir_all(root.join("tools")).unwrap();
    fs::write(root.join("tools/sealed_jail.sh"), b"#!/bin/sh\nexit 0\n").unwrap();
    fs::write(root.join("object.o"), b"object").unwrap();
    fs::write(root.join("query.txt"), b"query\n").unwrap();
}

#[test]
fn resolves_relative_absolute_symlink_and_parent_components() {
    let tmp = TempDir::new("resolve");
    let repo = tmp.path.join("repo");
    setup_repo(&repo);
    let canonical = fs::canonicalize(repo.join("tools/sealed_jail.sh")).unwrap();

    let relative =
        guard::resolve_canonical(Path::new("tools/sealed_jail.sh"), &repo, "driver").unwrap();
    assert_eq!(relative, canonical);
    let absolute = guard::resolve_canonical(&canonical, &repo, "driver").unwrap();
    assert_eq!(absolute, canonical);
    let parent = guard::resolve_canonical(
        Path::new("./tools/../tools/sealed_jail.sh"),
        &repo,
        "driver",
    )
    .unwrap();
    assert_eq!(parent, canonical);

    #[cfg(unix)]
    {
        let link = repo.join("driver-link");
        std::os::unix::fs::symlink("tools/sealed_jail.sh", &link).unwrap();
        let via_link = guard::resolve_canonical(Path::new("driver-link"), &repo, "driver").unwrap();
        assert_eq!(via_link, canonical);
        let via_abs_link = guard::resolve_canonical(&link, &repo, "driver").unwrap();
        assert_eq!(via_abs_link, canonical);
    }

    assert_eq!(
        guard::resolve_canonical(Path::new(""), &repo, "driver")
            .unwrap_err()
            .code,
        guard::GuardCode::Empty
    );
    assert_eq!(
        guard::resolve_canonical(Path::new("a\0b"), &repo, "driver")
            .unwrap_err()
            .code,
        guard::GuardCode::NulByte
    );
}

#[test]
fn preflight_accepts_identical_canonical_paths_and_cli_reports_it() {
    let tmp = TempDir::new("ok");
    let repo = tmp.path.join("repo");
    setup_repo(&repo);
    let object = repo.join("object.o");
    let query = repo.join("query.txt");
    let receipt = guard::preflight(&guard::PreflightRequest {
        repo_root: &repo,
        rehearsed_driver: Path::new("tools/../tools/sealed_jail.sh"),
        executed_driver: &repo.join("tools/sealed_jail.sh"),
        rehearsed_root: Path::new("."),
        executed_root: &repo,
        rehearsed_object: Some(Path::new("object.o")),
        executed_object: Some(&object),
        rehearsed_query: Some(Path::new("./query.txt")),
        executed_query: Some(&query),
    })
    .unwrap();
    assert!(receipt.ok);
    assert_eq!(receipt.driver_repo_relative, "tools/sealed_jail.sh");
    assert_eq!(
        receipt.executed_root_canonical,
        fs::canonicalize(&repo).unwrap().to_string_lossy()
    );
    assert!(!receipt.driver_sha256.is_empty());

    let output = Command::new(env!("CARGO_BIN_EXE_rehearsal_path_guard"))
        .args([
            "--root",
            repo.to_str().unwrap(),
            "--rehearsed",
            "tools/sealed_jail.sh",
            "--executed",
            repo.join("tools/sealed_jail.sh").to_str().unwrap(),
            "--rehearsed-root",
            ".",
            "--executed-root",
            repo.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("tekmerion.rehearsal-path-guard/1"),
        "{stdout}"
    );
    assert!(stdout.contains("\"ok\": true"), "{stdout}");
}

#[test]
fn preflight_refuses_mismatched_relative_absolute_symlink_parent_and_copied_bench_root() {
    let tmp = TempDir::new("mismatch");
    let repo = tmp.path.join("repo");
    setup_repo(&repo);
    fs::create_dir_all(repo.join(".bench/copied/tools")).unwrap();
    fs::write(
        repo.join(".bench/copied/tools/sealed_jail.sh"),
        b"#!/bin/sh\nexit 0\n",
    )
    .unwrap();
    fs::create_dir_all(repo.join("other")).unwrap();
    fs::write(repo.join("other/sealed_jail.sh"), b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("other/sealed_jail.sh", repo.join("alias.sh")).unwrap();
    }

    // different canonical drivers
    let err = guard::preflight(&guard::PreflightRequest {
        repo_root: &repo,
        rehearsed_driver: Path::new("tools/sealed_jail.sh"),
        executed_driver: Path::new("other/sealed_jail.sh"),
        rehearsed_root: &repo,
        executed_root: &repo,
        rehearsed_object: None,
        executed_object: None,
        rehearsed_query: None,
        executed_query: None,
    })
    .unwrap_err();
    assert_eq!(err.code, guard::GuardCode::RehearsalRunMismatch);

    // A copied driver under .bench (the recurring ROOT drift) is refused.
    let err = guard::preflight(&guard::PreflightRequest {
        repo_root: &repo,
        rehearsed_driver: Path::new(".bench/copied/tools/sealed_jail.sh"),
        executed_driver: Path::new(".bench/copied/tools/sealed_jail.sh"),
        rehearsed_root: &repo,
        executed_root: &repo,
        rehearsed_object: None,
        executed_object: None,
        rehearsed_query: None,
        executed_query: None,
    })
    .unwrap_err();
    assert_eq!(err.code, guard::GuardCode::ReservedPath);

    // Copied driver with ROOT resolving to .bench/ (root mismatch/refusal).
    let err = guard::preflight(&guard::PreflightRequest {
        repo_root: &repo,
        rehearsed_driver: Path::new("tools/sealed_jail.sh"),
        executed_driver: Path::new("tools/sealed_jail.sh"),
        rehearsed_root: &repo,
        executed_root: &repo.join(".bench/copied"),
        rehearsed_object: None,
        executed_object: None,
        rehearsed_query: None,
        executed_query: None,
    })
    .unwrap_err();
    assert_eq!(err.code, guard::GuardCode::ReservedPath);

    // An in-repo but wrong root is refused with RootMismatch.
    let err = guard::preflight(&guard::PreflightRequest {
        repo_root: &repo,
        rehearsed_driver: Path::new("tools/sealed_jail.sh"),
        executed_driver: Path::new("tools/sealed_jail.sh"),
        rehearsed_root: &repo,
        executed_root: &repo.join("other"),
        rehearsed_object: None,
        executed_object: None,
        rehearsed_query: None,
        executed_query: None,
    })
    .unwrap_err();
    assert_eq!(err.code, guard::GuardCode::RootMismatch);

    // A symlink that resolves to a different driver is a mismatch.
    #[cfg(unix)]
    {
        let err = guard::preflight(&guard::PreflightRequest {
            repo_root: &repo,
            rehearsed_driver: Path::new("tools/sealed_jail.sh"),
            executed_driver: Path::new("alias.sh"),
            rehearsed_root: &repo,
            executed_root: &repo,
            rehearsed_object: None,
            executed_object: None,
            rehearsed_query: None,
            executed_query: None,
        })
        .unwrap_err();
        assert_eq!(err.code, guard::GuardCode::RehearsalRunMismatch);
    }

    // A driver outside the repository is refused.
    let outside = TempDir::new("outside");
    let outside_driver = outside.path.join("sealed_jail.sh");
    fs::write(&outside_driver, b"#!/bin/sh\n").unwrap();
    let err = guard::preflight(&guard::PreflightRequest {
        repo_root: &repo,
        rehearsed_driver: &outside_driver,
        executed_driver: &outside_driver,
        rehearsed_root: &repo,
        executed_root: &repo,
        rehearsed_object: None,
        executed_object: None,
        rehearsed_query: None,
        executed_query: None,
    })
    .unwrap_err();
    assert_eq!(err.code, guard::GuardCode::OutsideRepo);

    let output = Command::new(env!("CARGO_BIN_EXE_rehearsal_path_guard"))
        .args([
            "--root",
            repo.to_str().unwrap(),
            "--rehearsed",
            "tools/sealed_jail.sh",
            "--executed",
            "other/sealed_jail.sh",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("rehearsed-run-mismatch"), "{stderr}");
}

#[test]
fn assert_same_path_normalises_parent_components() {
    let tmp = TempDir::new("same");
    let repo = tmp.path.join("repo");
    fs::create_dir_all(repo.join("a")).unwrap();
    fs::write(repo.join("x"), b"x").unwrap();
    fs::write(repo.join("y"), b"y").unwrap();
    let (a, b) =
        guard::assert_same_path(Path::new("a/../x"), Path::new("x"), &repo, "target").unwrap();
    assert_eq!(a, b);
    let err =
        guard::assert_same_path(Path::new("a/../y"), Path::new("x"), &repo, "target").unwrap_err();
    assert_eq!(err.code, guard::GuardCode::RehearsalRunMismatch);
}

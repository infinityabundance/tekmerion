//! Ported `tests/test_hf_direct_sync.py` (T11.131.8d).
//!
//! Exercises the native `hf_direct_sync` library and CLI on bounded local
//! bare repositories. No network and no Python runtime.

use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::hf_direct_sync as hds;

use crate::support::*;

fn git_env() -> Vec<(&'static str, &'static str)> {
    fixed_git_env("Test Author", "test@example.com")
}

fn git_ok(cwd: &Path, args: &[&str]) -> String {
    let env = git_env();
    let run = run_os(
        &std::iter::once("git")
            .chain(args.iter().copied())
            .collect::<Vec<_>>(),
        cwd,
        &env,
    );
    assert!(run.code == 0, "git {args:?} failed: {}", run.combined());
    run.stdout.trim().to_string()
}

fn make_repo(path: &Path, commits: &[(&str, &str)]) -> String {
    fs::create_dir_all(path).unwrap();
    git_ok(path, &["init", "-q", "-b", "main"]);
    git_ok(path, &["config", "core.hooksPath", "/dev/null"]);
    git_ok(path, &["config", "user.name", "Test Author"]);
    git_ok(path, &["config", "user.email", "test@example.com"]);
    git_ok(path, &["config", "commit.gpgsign", "false"]);
    for (index, (name, content)) in commits.iter().enumerate() {
        write_text(path, name, content);
        git_ok(path, &["add", name]);
        git_ok(path, &["commit", "-q", "-m", &format!("commit {index}")]);
    }
    git_ok(path, &["branch", "staging"]);
    git_ok(path, &["rev-parse", "staging"])
}

fn make_remote_with_refs(
    tmp: &Path,
    canonical: &Path,
    staging_sha: &str,
    main_sha: &str,
) -> PathBuf {
    let remote = tmp.join("remote.git");
    git_ok(tmp, &["init", "-q", "--bare", remote.to_str().unwrap()]);
    git_ok(
        canonical,
        &[
            "push",
            "-q",
            remote.to_str().unwrap(),
            &format!("{staging_sha}:refs/heads/staging"),
            &format!("{main_sha}:refs/heads/main"),
        ],
    );
    remote
}

#[test]
fn parse_remote_refs_splits_heads_tags_and_other() {
    let output = "1111111111111111111111111111111111111111\tHEAD\n\
2222222222222222222222222222222222222222\trefs/heads/main\n\
3333333333333333333333333333333333333333\trefs/heads/staging\n\
4444444444444444444444444444444444444444\trefs/tags/v1\n\
5555555555555555555555555555555555555555\trefs/pull/1/head\n";
    let (heads, tags, other) = hds::parse_remote_refs(output).unwrap();
    assert_eq!(
        heads,
        vec![
            (
                "2222222222222222222222222222222222222222".to_string(),
                "refs/heads/main".to_string()
            ),
            (
                "3333333333333333333333333333333333333333".to_string(),
                "refs/heads/staging".to_string()
            )
        ]
    );
    assert_eq!(
        tags,
        vec![(
            "4444444444444444444444444444444444444444".to_string(),
            "refs/tags/v1".to_string()
        )]
    );
    assert_eq!(
        other,
        vec![(
            "5555555555555555555555555555555555555555".to_string(),
            "refs/pull/1/head".to_string()
        )]
    );
}

#[test]
fn preflight_detects_oversized_non_lfs_and_accepts_pointer() {
    let tmp = TempDir::new("hf-preflight");
    let base = tmp.path();
    let repo = base.join("repo");
    let sha = make_repo(&repo, &[("big.bin", &"x".repeat(200))]);
    let repo_s = repo.to_string_lossy().into_owned();
    let result = hds::preflight(&repo_s, hds::DEFAULT_STAGING_REF, 100).unwrap();
    assert!(!result.ok);
    assert_eq!(result.staging, sha);
    assert_eq!(result.oversized_non_lfs.len(), 1);
    let item = &result.oversized_non_lfs[0];
    assert_eq!(item.path, "big.bin");
    assert_eq!(item.size, 200);
    assert!(hds::format_preflight(&result).contains("preflight BLOCKED"));

    let repo2 = base.join("repo2");
    let pointer = format!(
        "version https://git-lfs.github.com/spec/v1\noid sha256:{}\nsize 200\n",
        "0".repeat(64)
    );
    make_repo(&repo2, &[("big.bin", &pointer)]);
    let result2 = hds::preflight(&repo2.to_string_lossy(), hds::DEFAULT_STAGING_REF, 100).unwrap();
    assert!(result2.ok);
    assert!(hds::format_preflight(&result2).contains("preflight OK"));
}

#[test]
fn preflight_ok_for_small_files() {
    let tmp = TempDir::new("hf-small");
    let repo = tmp.path().join("repo");
    let sha = make_repo(&repo, &[("a.txt", "small")]);
    let result = hds::preflight(
        &repo.to_string_lossy(),
        hds::DEFAULT_STAGING_REF,
        hds::HF_MAX_NON_LFS_BYTES,
    )
    .unwrap();
    assert!(result.ok);
    assert_eq!(result.staging, sha);
    assert!(result.oversized_non_lfs.is_empty());
}

#[test]
fn verify_ok_and_failures() {
    let tmp = TempDir::new("hf-verify");
    let base = tmp.path();
    let repo = base.join("repo");
    let sha = make_repo(&repo, &[("a.txt", "one")]);
    let main_sha = git_ok(&repo, &["rev-parse", "main"]);
    let remote = make_remote_with_refs(base, &repo, &sha, &main_sha);
    let repo_s = repo.to_string_lossy().into_owned();
    let remote_s = remote.to_string_lossy().into_owned();

    let result = hds::verify_remote(
        &repo_s,
        &remote_s,
        hds::DEFAULT_STAGING_REF,
        hds::DEFAULT_MAIN_REF,
        Some(&main_sha),
        Some(60),
    )
    .unwrap();
    assert!(result.ok, "{:?}", result.errors);
    assert_eq!(result.remote_staging.as_deref(), Some(sha.as_str()));
    assert!(result.tags.is_empty());
    assert!(hds::format_verify(&result).contains("verify OK"));

    git_ok(&remote, &["update-ref", "refs/tags/vtest", &sha]);
    let result = hds::verify_remote(
        &repo_s,
        &remote_s,
        hds::DEFAULT_STAGING_REF,
        hds::DEFAULT_MAIN_REF,
        None,
        Some(60),
    )
    .unwrap();
    assert!(!result.ok);
    assert!(result.errors.iter().any(|e| e.contains("tag")));
    assert!(hds::format_verify(&result).contains("verify FAIL"));

    git_ok(&remote, &["update-ref", "-d", "refs/tags/vtest"]);
    git_ok(&remote, &["update-ref", "refs/heads/extra", &sha]);
    let result = hds::verify_remote(
        &repo_s,
        &remote_s,
        hds::DEFAULT_STAGING_REF,
        hds::DEFAULT_MAIN_REF,
        None,
        Some(60),
    )
    .unwrap();
    assert!(!result.ok);
    assert!(result
        .errors
        .iter()
        .any(|e| e.contains("unexpected branches")));
    git_ok(&remote, &["update-ref", "-d", "refs/heads/extra"]);

    git_ok(&repo, &["checkout", "-q", "staging"]);
    write_text(&repo, "b.txt", "two");
    git_ok(&repo, &["add", "b.txt"]);
    git_ok(&repo, &["commit", "-q", "-m", "second"]);
    git_ok(&repo, &["checkout", "-q", "main"]);
    let result = hds::verify_remote(
        &repo_s,
        &remote_s,
        hds::DEFAULT_STAGING_REF,
        hds::DEFAULT_MAIN_REF,
        None,
        Some(60),
    )
    .unwrap();
    assert!(!result.ok);
    assert!(result
        .errors
        .iter()
        .any(|e| e.contains("staging hash mismatch")));
}

#[test]
fn build_push_command_never_forces_implicitly() {
    let cmd = hds::build_push_command("huggingface", "refs/heads/staging", None, false).unwrap();
    assert!(!cmd.join(" ").contains("--force-with-lease"));
    assert_eq!(
        cmd[cmd.len() - 2..],
        [
            "huggingface".to_string(),
            "refs/heads/staging:refs/heads/staging".to_string()
        ]
    );
    let old = "a".repeat(40);
    let cmd =
        hds::build_push_command("huggingface", "refs/heads/staging", Some(&old), true).unwrap();
    assert!(cmd.contains(&format!("--force-with-lease=refs/heads/staging:{old}")));
    let err = hds::build_push_command("huggingface", "refs/heads/staging", None, true).unwrap_err();
    assert!(err.contains("requires --expect-old-staging"), "{err}");
}

#[test]
fn sync_fast_forward_local_bare() {
    let tmp = TempDir::new("hf-sync-ff");
    let base = tmp.path();
    let repo = base.join("repo");
    let first = make_repo(&repo, &[("a.txt", "one")]);
    let main_sha = first.clone();
    let remote = make_remote_with_refs(base, &repo, &first, &main_sha);
    git_ok(&repo, &["checkout", "-q", "staging"]);
    write_text(&repo, "b.txt", "two");
    git_ok(&repo, &["add", "b.txt"]);
    git_ok(&repo, &["commit", "-q", "-m", "second"]);
    let new_sha = git_ok(&repo, &["rev-parse", "staging"]);
    let result = hds::sync(
        &repo.to_string_lossy(),
        &remote.to_string_lossy(),
        hds::DEFAULT_STAGING_REF,
        false,
        None,
        Some(&main_sha),
        hds::HF_MAX_NON_LFS_BYTES,
        Some(60),
    )
    .unwrap();
    assert!(result.verification.ok, "{:?}", result.verification.errors);
    assert_eq!(
        result.verification.remote_staging.as_deref(),
        Some(new_sha.as_str())
    );
    assert_eq!(
        result.verification.remote_main.as_deref(),
        Some(main_sha.as_str())
    );
    assert!(result.push_output.contains("staging"));
}

#[test]
fn sync_refuses_non_fast_forward_without_transition_flag() {
    let tmp = TempDir::new("hf-sync-nonff");
    let base = tmp.path();
    let repo = base.join("repo");
    let first = make_repo(&repo, &[("a.txt", "one")]);
    git_ok(&repo, &["checkout", "-q", "--orphan", "other"]);
    git_ok(&repo, &["rm", "-q", "-rf", "."]);
    write_text(&repo, "c.txt", "other");
    git_ok(&repo, &["add", "c.txt"]);
    git_ok(&repo, &["commit", "-q", "-m", "other root"]);
    let other_sha = git_ok(&repo, &["rev-parse", "other"]);
    git_ok(&repo, &["checkout", "-q", "staging"]);
    let remote = make_remote_with_refs(base, &repo, &first, &first);
    git_ok(
        &repo,
        &[
            "push",
            "-q",
            "--force",
            remote.to_str().unwrap(),
            &format!("{other_sha}:refs/heads/staging"),
        ],
    );
    let err = hds::sync(
        &repo.to_string_lossy(),
        &remote.to_string_lossy(),
        hds::DEFAULT_STAGING_REF,
        false,
        None,
        None,
        hds::HF_MAX_NON_LFS_BYTES,
        Some(60),
    )
    .unwrap_err();
    assert!(err.contains("non-fast-forward"), "{err}");
    let result = hds::verify_remote(
        &repo.to_string_lossy(),
        &remote.to_string_lossy(),
        hds::DEFAULT_STAGING_REF,
        hds::DEFAULT_MAIN_REF,
        None,
        Some(60),
    )
    .unwrap();
    assert_eq!(result.remote_staging.as_deref(), Some(other_sha.as_str()));
}

#[test]
fn sync_transition_force_with_lease() {
    let tmp = TempDir::new("hf-sync-lease");
    let base = tmp.path();
    let repo = base.join("repo");
    let first = make_repo(&repo, &[("a.txt", "one")]);
    git_ok(&repo, &["checkout", "-q", "--orphan", "other"]);
    git_ok(&repo, &["rm", "-q", "-rf", "."]);
    write_text(&repo, "c.txt", "other");
    git_ok(&repo, &["add", "c.txt"]);
    git_ok(&repo, &["commit", "-q", "-m", "other root"]);
    let other_sha = git_ok(&repo, &["rev-parse", "other"]);
    git_ok(&repo, &["checkout", "-q", "staging"]);
    let remote = make_remote_with_refs(base, &repo, &first, &first);
    git_ok(
        &repo,
        &[
            "push",
            "-q",
            "--force",
            remote.to_str().unwrap(),
            &format!("{other_sha}:refs/heads/staging"),
        ],
    );
    let result = hds::sync(
        &repo.to_string_lossy(),
        &remote.to_string_lossy(),
        hds::DEFAULT_STAGING_REF,
        true,
        Some(&other_sha),
        Some(&first),
        hds::HF_MAX_NON_LFS_BYTES,
        Some(60),
    )
    .unwrap();
    assert!(result.verification.ok, "{:?}", result.verification.errors);
    assert_eq!(
        result.verification.remote_staging.as_deref(),
        Some(first.as_str())
    );
    assert_eq!(
        result.verification.remote_main.as_deref(),
        Some(first.as_str())
    );
    let err = hds::sync(
        &repo.to_string_lossy(),
        &remote.to_string_lossy(),
        hds::DEFAULT_STAGING_REF,
        true,
        Some(&"0".repeat(40)),
        None,
        hds::HF_MAX_NON_LFS_BYTES,
        Some(60),
    )
    .unwrap_err();
    assert!(err.contains("lease precondition failed"), "{err}");
}

#[test]
fn sync_refuses_blocked_preflight() {
    let tmp = TempDir::new("hf-sync-blocked");
    let base = tmp.path();
    let repo = base.join("repo");
    let sha = make_repo(&repo, &[("big.bin", &"x".repeat(200))]);
    let remote = make_remote_with_refs(base, &repo, &sha, &sha);
    let err = hds::sync(
        &repo.to_string_lossy(),
        &remote.to_string_lossy(),
        hds::DEFAULT_STAGING_REF,
        false,
        None,
        None,
        100,
        Some(60),
    )
    .unwrap_err();
    assert!(err.contains("blocked by non-LFS"), "{err}");
}

#[test]
fn cli_check_exit_codes() {
    let tmp = TempDir::new("hf-cli");
    let base = tmp.path();
    let repo = base.join("repo");
    let sha = make_repo(&repo, &[("a.txt", "one")]);
    let remote = make_remote_with_refs(base, &repo, &sha, &sha);
    let args: Vec<String> = vec![
        "--canonical".into(),
        repo.to_string_lossy().into_owned(),
        "--remote".into(),
        remote.to_string_lossy().into_owned(),
        "--check".into(),
        "--timeout".into(),
        "60".into(),
    ];
    let out = run_bin("hf_direct_sync", &args);
    assert_eq!(out.code, 0, "{}", out.combined());
    assert!(out.combined().contains("verify OK"));

    git_ok(&remote, &["update-ref", "refs/heads/staging", &sha]);
    git_ok(&repo, &["checkout", "-q", "staging"]);
    write_text(&repo, "b.txt", "two");
    git_ok(&repo, &["add", "b.txt"]);
    git_ok(&repo, &["commit", "-q", "-m", "second"]);
    let out = run_bin("hf_direct_sync", &args);
    assert_eq!(out.code, 1, "{}", out.combined());
    assert!(out.combined().contains("verify FAIL"));
}

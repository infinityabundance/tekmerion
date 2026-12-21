//! Ported `tests/test_todo_lint.py` and `tests/test_commit_attribution.py`
//! (T11.131.8a).

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::commit_attribution::{filter_mirror_message, run_cli};
use tekmerion::tools::todo_index;
use tekmerion::tools::todo_lint;

use crate::support::*;

fn todo_fixture() -> TempDir {
    let tmp = TempDir::new("todo");
    let root = tmp.path();
    fs::create_dir_all(root.join("research/todo-archive")).unwrap();
    fs::create_dir_all(root.join("research/todo-open")).unwrap();
    write_text(
        root,
        "TODO.md",
        "# TODO\n\n## T11.125 — active\n\n- [ ] **T11.125.1 (P0) Open task.** Acceptance: do it.\n\n",
    );
    write_text(
        root,
        "research/todo-open/T11.100.md",
        "# TODO open backlog — T11.100\n\n## T11.100 — old\n\n- [~] **T11.100.1 (P1) In-progress backlog.** Acceptance: later.\n\n",
    );
    write_text(
        root,
        "research/todo-archive/T11.99.md",
        "# TODO archive — T11.99\n\n## T11.99 — old done\n\n- [x] **T11.99.1 (P1) Finished.** Acceptance: met.\n  - **Archive-record:** status=done; receipt/evidence=[research/receipts/r.md](../../research/receipts/r.md)\n\n",
    );
    let (doc, md) = todo_index::build_index(root);
    fs::write(
        root.join(todo_index::INDEX_JSON_REL),
        todo_index::render_json(&doc),
    )
    .unwrap();
    fs::write(
        root.join(todo_index::INDEX_MD_REL),
        todo_index::render_markdown(&md),
    )
    .unwrap();
    tmp
}

#[test]
fn test_todo_lint_index_and_lint_pass_on_valid_fixture() {
    let tmp = todo_fixture();
    let root = tmp.path();
    let (doc, _) = todo_index::build_index(root);
    let counts = doc.get("counts").unwrap();
    assert_eq!(counts.get_i64("total"), Some(3));
    assert_eq!(counts.get_i64("open"), Some(2));
    assert_eq!(counts.get_i64("done"), Some(1));
    assert_eq!(todo_lint::check(root, 10000), Vec::<String>::new());
}

#[test]
fn test_todo_lint_index_is_deterministic_and_detects_staleness() {
    let tmp = todo_fixture();
    let root = tmp.path();
    let (doc1, md1) = todo_index::build_index(root);
    let (doc2, md2) = todo_index::build_index(root);
    assert_eq!(
        todo_index::render_json(&doc1),
        todo_index::render_json(&doc2)
    );
    assert_eq!(md1, md2);
    fs::write(root.join(todo_index::INDEX_MD_REL), "stale\n").unwrap();
    let problems = todo_index::check_outputs(root);
    assert!(problems.iter().any(|p| p.contains("todo-index.md")));
}

#[test]
fn test_todo_lint_rejects_size_limit_and_done_item_in_active() {
    let tmp = todo_fixture();
    let root = tmp.path();
    let problems = todo_lint::check(root, 10);
    assert!(problems
        .iter()
        .any(|p| p.contains("above the 10-byte limit")));
    let mut todo = fs::read_to_string(root.join("TODO.md")).unwrap();
    todo.push_str("- [x] **T11.125.2 Done in active.**\n");
    fs::write(root.join("TODO.md"), todo).unwrap();
    let index = run_bin(
        "todo_index",
        &["--root".to_string(), root.to_string_lossy().into_owned()],
    );
    assert_eq!(index.code, 0, "{}", index.combined());
    let problems = todo_lint::check(root, 10000);
    assert!(problems.iter().any(|p| p.contains("done item")));
}

#[test]
fn test_todo_lint_archive_requires_archive_record() {
    let tmp = todo_fixture();
    let root = tmp.path();
    let archive = root.join("research/todo-archive/T11.99.md");
    let text = fs::read_to_string(&archive).unwrap().replace(
        "  - **Archive-record:** status=done; receipt/evidence=[research/receipts/r.md](../../research/receipts/r.md)\n",
        "",
    );
    fs::write(&archive, text).unwrap();
    let index = run_bin(
        "todo_index",
        &["--root".to_string(), root.to_string_lossy().into_owned()],
    );
    assert_eq!(index.code, 0, "{}", index.combined());
    let problems = todo_lint::check(root, 10000);
    assert!(problems.iter().any(|p| p.contains("Archive-record")));
}

fn make_attr_repo(tmp: &TempDir) -> (PathBuf, String, String, String) {
    let repo = tmp.path().join("repo");
    init_git_repo(&repo);
    let env = fixed_git_env("Test Author", "test@example.invalid");
    write_file(&repo, "file.txt", b"base\n");
    git(&repo, &["add", "file.txt"], &env);
    git(&repo, &["commit", "-q", "-m", "base"], &env);
    write_file(&repo, "file.txt", b"change\n");
    git(&repo, &["add", "file.txt"], &env);
    let message = "change\n\nBody.\n\nCo-authored-by: Example <example@example.com>\n";
    git(&repo, &["commit", "-q", "-m", message], &env);
    let canonical = git(&repo, &["rev-parse", "HEAD"], &env);
    let parent = git(&repo, &["rev-parse", "HEAD^"], &env);
    (repo, canonical, parent, message.to_string())
}

#[test]
fn test_commit_attribution_trailer_is_refused() {
    let message = "T11.x: example\n\nBody.\n\nCo-authored-by: Example <example@example.com>\n";
    let run = run_cli(&[
        "check".to_string(),
        "--message-text".to_string(),
        message.to_string(),
    ]);
    assert_eq!(run, 1);
    // Capture same output through the binary path used by the hook.
    let bin = run_bin(
        "commit_attribution",
        &[
            "check".to_string(),
            "--message-text".to_string(),
            message.to_string(),
        ],
    );
    assert_eq!(bin.code, 1);
    assert!(
        bin.stderr.contains("forbidden co-author trailer"),
        "{}",
        bin.combined()
    );
}

#[test]
fn test_commit_attribution_trailer_case_and_indent_are_refused() {
    for trailer in [
        "co-authored-by: A <a@example.com>",
        "  Co-Authored-By: B <b@example.com>",
    ] {
        let bin = run_bin(
            "commit_attribution",
            &[
                "check".to_string(),
                "--message-text".to_string(),
                format!("Subject\n\n{trailer}\n"),
            ],
        );
        assert_eq!(bin.code, 1, "{trailer}: {}", bin.combined());
    }
}

#[test]
fn test_commit_attribution_body_mentions_and_plain_message_are_allowed() {
    let message = "Subject\n\nDiscussion of Co-authored-by: in prose is not a trailer.\n";
    let bin = run_bin(
        "commit_attribution",
        &[
            "check".to_string(),
            "--message-text".to_string(),
            message.to_string(),
        ],
    );
    assert_eq!(bin.code, 0, "{}", bin.combined());
}

#[test]
fn test_commit_attribution_message_file_check() {
    let tmp = TempDir::new("attr-msg");
    let path = tmp.path().join("msg");
    fs::write(
        &path,
        "Subject\n\nCo-authored-by: Example <example@example.com>\n",
    )
    .unwrap();
    let bin = run_bin(
        "commit_attribution",
        &[
            "check".to_string(),
            "--message-file".to_string(),
            path.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(bin.code, 1, "{}", bin.combined());
    fs::write(&path, "Subject\n").unwrap();
    let bin = run_bin(
        "commit_attribution",
        &[
            "check".to_string(),
            "--message-file".to_string(),
            path.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(bin.code, 0, "{}", bin.combined());
}

#[test]
fn test_commit_attribution_mirror_filter_strips_all_coauthor_trailer_lines() {
    let message = "Subject\n\nBody line.\n\nCo-authored-by: Example <example@example.com>\nco-authored-by: Another <another@example.com>\n";
    assert_eq!(filter_mirror_message(message), "Subject\n\nBody line.\n\n");
}

#[test]
fn test_commit_attribution_filtered_commit_preserves_metadata_and_removes_trailer() {
    let tmp = TempDir::new("attr-mirror");
    let (repo, canonical, parent, _) = make_attr_repo(&tmp);
    let env = fixed_git_env("Test Author", "test@example.invalid");
    let raw = git(&repo, &["cat-file", "commit", &canonical], &env);
    let tree = raw
        .lines()
        .find(|line| line.starts_with("tree "))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .to_string();
    let run = run_bin_in(
        "commit_attribution",
        &[
            "mirror-commit".to_string(),
            "--git-dir".to_string(),
            repo.join(".git").to_string_lossy().into_owned(),
            "--canonical-commit".to_string(),
            canonical.clone(),
            "--parent".to_string(),
            parent.clone(),
            "--update-ref".to_string(),
            "refs/heads/mirror".to_string(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    let mirror = run.stdout.trim().to_string();
    let mirror_raw = git(&repo, &["cat-file", "commit", &mirror], &env);
    assert!(raw.contains("Co-authored-by: Example"));
    assert!(!mirror_raw.contains("Co-authored-by:"));
    assert!(mirror_raw.contains("Body."));
    assert!(mirror_raw.contains(&format!("tree {tree}")));
    assert!(mirror_raw.contains(&format!("parent {parent}")));
    assert_eq!(
        git(&repo, &["rev-parse", "refs/heads/mirror"], &env),
        mirror
    );
    let failed = run_bin_in(
        "commit_attribution",
        &[
            "check-refs".to_string(),
            "--git-dir".to_string(),
            repo.join(".git").to_string_lossy().into_owned(),
            "--ref".to_string(),
            "refs/heads/main".to_string(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(failed.code, 1, "{}", failed.combined());
    assert!(failed.stderr.contains("Co-authored-by: Example"));
    let clean = run_bin_in(
        "commit_attribution",
        &[
            "check-refs".to_string(),
            "--git-dir".to_string(),
            repo.join(".git").to_string_lossy().into_owned(),
            "--ref".to_string(),
            "refs/heads/mirror".to_string(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(clean.code, 0, "{}", clean.combined());
}

#[test]
fn test_commit_attribution_hook_invokes_trailer_gate_before_subject_check() {
    let hook = fs::read_to_string(repo_root().join(".githooks/commit-msg")).unwrap();
    let pre = fs::read_to_string(repo_root().join(".githooks/pre-commit")).unwrap();
    assert!(hook.contains("commit_attribution check"));
    assert!(hook.contains("commit_subject_check"));
    assert!(
        hook.find("commit_attribution check").unwrap()
            < hook.find("commit_subject_check --staged").unwrap()
    );
    assert!(pre.contains("commit_attribution check"));
    assert!(pre.contains("commit_subject_check"));
    assert!(!hook.contains("python3"));
    assert!(!pre.contains("python3"));
}

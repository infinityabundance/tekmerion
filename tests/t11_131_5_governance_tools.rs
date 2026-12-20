//! T11.131.5 integration tests: native governance tools with recorded parity
//! fixtures. No Python is invoked; git fixtures are local temporary repos and
//! no network is used.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tekmerion::tools::gov_util;
use tekmerion::tools::json;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo().join("tests/fixtures/t11_131_5")
}

fn scratch(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-5-{tag}-{}-{}-{nanos}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn run_bin(name: &str, args: &[&str], cwd: &Path) -> Output {
    Command::new(name)
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap_or_else(|error| panic!("running {name}: {error}"))
}

fn bin(name: &str) -> String {
    match name {
        "todo_index" => env!("CARGO_BIN_EXE_todo_index").to_string(),
        "todo_lint" => env!("CARGO_BIN_EXE_todo_lint").to_string(),
        "todo_split" => env!("CARGO_BIN_EXE_todo_split").to_string(),
        "receipt_lint" => env!("CARGO_BIN_EXE_receipt_lint").to_string(),
        "commit_subject_check" => env!("CARGO_BIN_EXE_commit_subject_check").to_string(),
        "commit_attribution" => env!("CARGO_BIN_EXE_commit_attribution").to_string(),
        "hf_direct_sync" => env!("CARGO_BIN_EXE_hf_direct_sync").to_string(),
        "hf_mirror_map" => env!("CARGO_BIN_EXE_hf_mirror_map").to_string(),
        "library_trust_guard" => env!("CARGO_BIN_EXE_library_trust_guard").to_string(),
        "preserve_binaries" => env!("CARGO_BIN_EXE_preserve_binaries").to_string(),
        "re_adjudicate" => env!("CARGO_BIN_EXE_re_adjudicate").to_string(),
        "strict_endpoint" => env!("CARGO_BIN_EXE_strict_endpoint").to_string(),
        other => panic!("unknown bin {other}"),
    }
}

fn combined(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn read_fixture(rel: &str) -> String {
    fs::read_to_string(fixtures().join(rel)).unwrap_or_else(|e| panic!("fixture {rel}: {e}"))
}

fn git(dir: &Path, args: &[&str], envs: &[(&str, &str)]) -> String {
    let mut command = Command::new("git");
    command.args(args).current_dir(dir);
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command
        .output()
        .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    assert!(
        output.status.success(),
        "git {args:?} failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn fixed_git_env<'a>(name: &'a str, email: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![
        ("GIT_AUTHOR_NAME", name),
        ("GIT_AUTHOR_EMAIL", email),
        ("GIT_AUTHOR_DATE", "1700000000 +0000"),
        ("GIT_COMMITTER_NAME", name),
        ("GIT_COMMITTER_EMAIL", email),
        ("GIT_COMMITTER_DATE", "1700000000 +0000"),
    ]
}

fn init_repo(path: &Path, name: &str, email: &str) {
    fs::create_dir_all(path).unwrap();
    let env = fixed_git_env(name, email);
    git(path, &["init", "-q", "-b", "main"], &env);
    git(path, &["config", "user.name", name], &env);
    git(path, &["config", "user.email", email], &env);
    git(path, &["config", "core.hooksPath", "/dev/null"], &env);
}

// ---------------------------------------------------------------------------
// TODO tools
// ---------------------------------------------------------------------------

#[test]
fn todo_index_lint_and_split_match_fixtures_and_real_repository() {
    let tmp = scratch("todo-valid");
    copy_dir(&fixtures().join("todo_valid"), &tmp);
    let out = run_bin(
        &bin("todo_index"),
        &["--root", tmp.to_str().unwrap()],
        &repo(),
    );
    assert!(out.status.success(), "{}", combined(&out));
    assert_eq!(
        fs::read_to_string(tmp.join("research/todo-index.json")).unwrap(),
        read_fixture("todo_index_fixture.json")
    );
    assert_eq!(
        fs::read_to_string(tmp.join("research/todo-index.md")).unwrap(),
        read_fixture("todo_index_fixture.md")
    );
    let lint = run_bin(
        &bin("todo_lint"),
        &["--root", tmp.to_str().unwrap()],
        &repo(),
    );
    assert!(lint.status.success(), "{}", combined(&lint));
    assert!(String::from_utf8_lossy(&lint.stdout).starts_with("todo_lint: OK TODO.md="));

    // Add a done item to the active TODO: lint refuses.
    let mut todo = fs::read_to_string(tmp.join("TODO.md")).unwrap();
    todo.push_str("- [x] **T11.125.2 Done in active.**\n");
    fs::write(tmp.join("TODO.md"), todo).unwrap();
    let refresh = run_bin(
        &bin("todo_index"),
        &["--root", tmp.to_str().unwrap()],
        &repo(),
    );
    assert!(refresh.status.success(), "{}", combined(&refresh));
    let failed = run_bin(
        &bin("todo_lint"),
        &["--root", tmp.to_str().unwrap()],
        &repo(),
    );
    assert!(!failed.status.success());
    assert!(combined(&failed).contains("done item"));
    let _ = fs::remove_dir_all(&tmp);

    // Split fixture parity.
    let split = scratch("todo-split");
    copy_dir(&fixtures().join("todo_split_input"), &split);
    let out = run_bin(
        &bin("todo_split"),
        &["--root", split.to_str().unwrap()],
        &repo(),
    );
    assert!(out.status.success(), "{}", combined(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        read_fixture("todo_split_stdout.txt")
    );
    for rel in [
        "TODO.md",
        "research/todo-archive/00-original-preamble.md",
        "research/todo-archive/T11.125.md",
        "research/todo-open/T11.100.md",
    ] {
        assert_eq!(
            fs::read_to_string(split.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")),
            read_fixture(&format!("todo_split_expected/{rel}")),
            "{rel}"
        );
    }
    let _ = fs::remove_dir_all(&split);

    // Real repository: the committed index is fresh and TODO.md passes lint.
    let check = run_bin(&bin("todo_index"), &["--check"], &repo());
    assert!(check.status.success(), "{}", combined(&check));
    assert_eq!(String::from_utf8_lossy(&check.stdout), "todo_index: OK\n");
    let real_lint = run_bin(&bin("todo_lint"), &[], &repo());
    assert!(real_lint.status.success(), "{}", combined(&real_lint));
    assert!(String::from_utf8_lossy(&real_lint.stdout).starts_with("todo_lint: OK TODO.md="));
}

// ---------------------------------------------------------------------------
// receipt_lint
// ---------------------------------------------------------------------------

#[test]
fn receipt_lint_matches_recorded_self_test_and_fixture_and_real_ledger() {
    let selftest = run_bin(&bin("receipt_lint"), &["--self-test"], &repo());
    assert!(selftest.status.success(), "{}", combined(&selftest));
    assert_eq!(
        String::from_utf8_lossy(&selftest.stdout),
        read_fixture("receipt_lint_selftest.txt")
    );

    let target = fixtures().join("receipts_fixture");
    let out = run_bin(&bin("receipt_lint"), &[target.to_str().unwrap()], &repo());
    assert_eq!(out.status.code(), Some(1));
    let rendered = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
    .replace(target.to_str().unwrap(), "<DIR>");
    assert_eq!(rendered, read_fixture("receipt_lint_fixture.txt"));

    let real = run_bin(&bin("receipt_lint"), &[], &repo());
    assert!(real.status.success(), "{}", combined(&real));
    assert!(String::from_utf8_lossy(&real.stdout).contains("0 offender(s)"));
}

// ---------------------------------------------------------------------------
// commit_subject_check and commit_attribution
// ---------------------------------------------------------------------------

#[test]
fn commit_subject_check_matches_recorded_self_test_and_fixture_cases() {
    let selftest = run_bin(&bin("commit_subject_check"), &["--selftest"], &repo());
    assert!(selftest.status.success(), "{}", combined(&selftest));
    assert_eq!(
        String::from_utf8_lossy(&selftest.stdout),
        read_fixture("commit_subject_selftest.txt")
    );

    let cases: [(&str, &[&str]); 3] = [
        (
            "pass_bound",
            &[
                "--repo",
                ".",
                "--receipt",
                "tests/fixtures/t11_131_5/subject/receipt.md",
                "T11.x: close BIGNUM_MADD_CORRECT",
            ],
        ),
        (
            "refuse_no_receipt",
            &[
                "--repo",
                ".",
                "T11.66.3b: close the terminal exit stitch architecture-neutrally",
            ],
        ),
        (
            "refuse_admission_banner",
            &[
                "--repo",
                ".",
                "--receipt",
                "tests/fixtures/t11_131_5/subject/banner.md",
                "T11.66.3b: the emitter-only x86 madd answer is admitted",
            ],
        ),
    ];
    for (name, args) in cases {
        let out = run_bin(&bin("commit_subject_check"), args, &repo());
        let rendered = format!(
            "rc={}\nSTDOUT:\n{}STDERR:\n{}",
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            rendered,
            read_fixture(&format!("subject/{name}.txt")),
            "{name}"
        );
    }
}

#[test]
fn commit_subject_check_index_mode_reads_staged_blobs() {
    let tmp = scratch("commit-subject-index");
    let env = fixed_git_env("Test Author", "author@example.com");
    git(&tmp, &["init", "-q", "-b", "main"], &env);
    git(&tmp, &["config", "core.hooksPath", "/dev/null"], &env);
    fs::create_dir_all(tmp.join("research/receipts")).unwrap();
    fs::create_dir_all(tmp.join("research/evidence")).unwrap();
    let evidence = "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e49 hyp=0 mask=[1, 2, 3]\n";
    fs::write(tmp.join("research/evidence/ev.md"), evidence).unwrap();
    let sha = tekmerion::tools::sha256::hex(evidence.as_bytes());
    let receipt = format!(
        "claim_evidence=research/evidence/ev.md\nclaim_evidence_sha256={sha}\ntransition=checked\ntarget=BIGNUM_MADD_CORRECT\n"
    );
    fs::write(tmp.join("research/receipts/r.md"), receipt).unwrap();
    git(
        &tmp,
        &["add", "research/evidence/ev.md", "research/receipts/r.md"],
        &env,
    );
    let message = tmp.join("msg.txt");
    fs::write(&message, "T11.x: close BIGNUM_MADD_CORRECT\n").unwrap();
    let out = run_bin(
        &bin("commit_subject_check"),
        &[
            "--staged",
            "--message-file",
            message.to_str().unwrap(),
            "--repo",
            tmp.to_str().unwrap(),
        ],
        &repo(),
    );
    assert!(out.status.success(), "{}", combined(&out));
    assert!(String::from_utf8_lossy(&out.stdout).contains("PASS subject="));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn commit_attribution_mirror_fixture_is_deterministic_and_strips_trailers() {
    let fixture_text = read_fixture("commit_attribution_fixture.json");
    let fixture = json::parse(fixture_text.as_bytes()).unwrap();
    let canonical = fixture.get_str("canonical").unwrap();
    let parent = fixture.get_str("parent").unwrap();
    let expected_mirror = fixture.get_str("mirror").unwrap();
    let base_tree = fixture.get_str("base_tree").unwrap();

    let tmp = scratch("commit-attribution");
    let env = fixed_git_env("Test Author", "author@example.com");
    git(&tmp, &["init", "-q", "-b", "main"], &env);
    git(&tmp, &["config", "core.hooksPath", "/dev/null"], &env);
    fs::write(tmp.join("file.txt"), "base\n").unwrap();
    git(&tmp, &["add", "file.txt"], &env);
    git(&tmp, &["commit", "-q", "-m", "base"], &env);
    fs::write(tmp.join("file.txt"), "change\n").unwrap();
    git(&tmp, &["add", "file.txt"], &env);
    let message = "change\n\nBody.\n\nCo-authored-by: Example <example@example.com>\n";
    git(&tmp, &["commit", "-q", "-m", message], &env);
    let actual_canonical = git(&tmp, &["rev-parse", "HEAD"], &env);
    assert_eq!(actual_canonical, canonical);

    let git_dir = tmp.join(".git");
    let out = run_bin(
        &bin("commit_attribution"),
        &[
            "mirror-commit",
            "--git-dir",
            git_dir.to_str().unwrap(),
            "--canonical-commit",
            canonical,
            "--parent",
            parent,
            "--update-ref",
            "refs/heads/mirror",
        ],
        &repo(),
    );
    assert!(out.status.success(), "{}", combined(&out));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), expected_mirror);
    let mirror_message = git(&tmp, &["cat-file", "commit", expected_mirror], &env);
    assert!(!mirror_message.contains("Co-authored-by:"));
    assert!(mirror_message.contains("Body."));
    assert!(mirror_message.contains(&format!("tree {base_tree}")));
    assert!(mirror_message.contains(&format!("parent {parent}")));
    assert_eq!(
        git(&tmp, &["rev-parse", "refs/heads/mirror"], &env),
        expected_mirror
    );

    let clean = run_bin(
        &bin("commit_attribution"),
        &[
            "check-refs",
            "--git-dir",
            git_dir.to_str().unwrap(),
            "--ref",
            "refs/heads/mirror",
        ],
        &repo(),
    );
    assert!(clean.status.success(), "{}", combined(&clean));
    assert_eq!(
        String::from_utf8_lossy(&clean.stdout),
        "commit_attribution: clean refs=1\n"
    );

    let unclean = run_bin(
        &bin("commit_attribution"),
        &[
            "check-refs",
            "--git-dir",
            git_dir.to_str().unwrap(),
            "--ref",
            "refs/heads/main",
        ],
        &repo(),
    );
    assert_eq!(unclean.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&unclean.stderr).contains("Co-authored-by: Example"));

    let check = run_bin(
        &bin("commit_attribution"),
        &["check", "--message-text", message],
        &repo(),
    );
    assert_eq!(check.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&check.stderr).contains("forbidden co-author trailer"));

    assert_eq!(
        tekmerion::tools::commit_attribution::filter_mirror_message(message),
        "change\n\nBody.\n\n"
    );
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// HF direct sync and mirror map
// ---------------------------------------------------------------------------

fn make_hf_repos(base: &Path) -> BTreeMapLike {
    let mut recipe = BTreeMapLike::default();
    let canonical = base.join("repo");
    init_repo(&canonical, "Test Author", "test@example.com");
    let env = fixed_git_env("Test Author", "test@example.com");
    fs::write(canonical.join("a.txt"), "one").unwrap();
    git(&canonical, &["add", "a.txt"], &env);
    git(&canonical, &["commit", "-q", "-m", "commit 1"], &env);
    git(&canonical, &["branch", "staging"], &env);
    let first = git(&canonical, &["rev-parse", "staging"], &env);
    git(&canonical, &["checkout", "-q", "staging"], &env);
    fs::write(canonical.join("b.txt"), "two").unwrap();
    git(&canonical, &["add", "b.txt"], &env);
    git(&canonical, &["commit", "-q", "-m", "second"], &env);
    let second = git(&canonical, &["rev-parse", "staging"], &env);
    let remote = base.join("remote.git");
    git(
        base,
        &["init", "-q", "--bare", remote.to_str().unwrap()],
        &env,
    );
    git(
        &canonical,
        &[
            "push",
            "-q",
            remote.to_str().unwrap(),
            &format!("{second}:refs/heads/staging"),
            &format!("{first}:refs/heads/main"),
        ],
        &env,
    );
    recipe.insert("canonical_first".into(), first.clone());
    recipe.insert("canonical_second".into(), second.clone());

    let big = base.join("big");
    init_repo(&big, "Test Author", "test@example.com");
    fs::write(big.join("big.bin"), "x".repeat(200)).unwrap();
    git(&big, &["add", "big.bin"], &env);
    git(&big, &["commit", "-q", "-m", "commit 0"], &env);
    git(&big, &["branch", "staging"], &env);
    recipe.insert(
        "big_staging".into(),
        git(&big, &["rev-parse", "staging"], &env),
    );

    let pointer = base.join("ptr");
    init_repo(&pointer, "Test Author", "test@example.com");
    let pointer_text = format!(
        "version https://git-lfs.github.com/spec/v1\noid sha256:{}\nsize 200\n",
        "0".repeat(64)
    );
    fs::write(pointer.join("big.bin"), pointer_text).unwrap();
    git(&pointer, &["add", "big.bin"], &env);
    git(&pointer, &["commit", "-q", "-m", "commit 0"], &env);
    git(&pointer, &["branch", "staging"], &env);
    recipe.insert(
        "pointer_staging".into(),
        git(&pointer, &["rev-parse", "staging"], &env),
    );

    // Mirror repo: same subjects/parents, different identity.
    let mirror = base.join("mirror");
    init_repo(&mirror, "Mirror Author", "mirror@example.com");
    let menv = fixed_git_env("Mirror Author", "mirror@example.com");
    fs::write(mirror.join("a.txt"), "one").unwrap();
    git(&mirror, &["add", "a.txt"], &menv);
    git(&mirror, &["commit", "-q", "-m", "commit 1"], &menv);
    git(&mirror, &["branch", "staging"], &menv);
    let mirror_first = git(&mirror, &["rev-parse", "staging"], &menv);
    git(&mirror, &["checkout", "-q", "staging"], &menv);
    fs::write(mirror.join("b.txt"), "two").unwrap();
    git(&mirror, &["add", "b.txt"], &menv);
    git(&mirror, &["commit", "-q", "-m", "second"], &menv);
    let mirror_second = git(&mirror, &["rev-parse", "staging"], &menv);
    git(
        &mirror,
        &["update-ref", "refs/remotes/hf/main", &mirror_first],
        &menv,
    );
    recipe.insert("mirror_first".into(), mirror_first);
    recipe.insert("mirror_second".into(), mirror_second);
    recipe.paths = vec![
        ("canonical".into(), canonical),
        ("remote".into(), remote),
        ("big".into(), big),
        ("pointer".into(), pointer),
        ("mirror".into(), mirror),
    ];
    recipe
}

#[derive(Default)]
struct BTreeMapLike {
    values: std::collections::BTreeMap<String, String>,
    paths: Vec<(String, PathBuf)>,
}

impl BTreeMapLike {
    fn insert(&mut self, key: String, value: String) {
        self.values.insert(key, value);
    }
    fn path(&self, name: &str) -> PathBuf {
        self.paths
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, path)| path.clone())
            .unwrap()
    }
}

#[test]
fn hf_direct_sync_and_mirror_map_match_recorded_local_fixtures() {
    let recipe_doc = json::parse(read_fixture("hf_recipe.json").as_bytes()).unwrap();
    let expected_doc = json::parse(read_fixture("hf_fixture_expected.json").as_bytes()).unwrap();
    let base = scratch("hf-fixture");
    let repos = make_hf_repos(&base);
    assert_eq!(
        repos.values.get("canonical_first").map(String::as_str),
        recipe_doc.get_str("canonical_first")
    );
    assert_eq!(
        repos.values.get("canonical_second").map(String::as_str),
        recipe_doc.get_str("canonical_second")
    );
    assert_eq!(
        repos.values.get("big_staging").map(String::as_str),
        recipe_doc.get_str("big_staging")
    );
    assert_eq!(
        repos.values.get("pointer_staging").map(String::as_str),
        recipe_doc.get_str("pointer_staging")
    );
    assert_eq!(
        repos.values.get("mirror_first").map(String::as_str),
        recipe_doc.get_str("mirror_first")
    );
    assert_eq!(
        repos.values.get("mirror_second").map(String::as_str),
        recipe_doc.get_str("mirror_second")
    );

    let norm = |text: &str| text.replace(base.to_str().unwrap(), "<BASE>");
    let expected_case = |name: &str| -> (i64, String, String) {
        let case = expected_doc.get(name).unwrap();
        (
            case.get_i64("rc").unwrap(),
            case.get_str("stdout").unwrap().to_string(),
            case.get_str("stderr").unwrap().to_string(),
        )
    };
    let check_case = |name: &str, args: &[String]| {
        let strings: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = run_bin(&bin("hf_direct_sync"), &strings, &repo());
        let (rc, stdout, stderr) = expected_case(name);
        assert_eq!(out.status.code().map(i64::from), Some(rc), "{name}");
        assert_eq!(
            norm(&String::from_utf8_lossy(&out.stdout)),
            stdout,
            "{name}"
        );
        assert_eq!(
            norm(&String::from_utf8_lossy(&out.stderr)),
            stderr,
            "{name}"
        );
    };
    let canonical = repos.path("canonical");
    let remote = repos.path("remote");
    let big = repos.path("big");
    let pointer = repos.path("pointer");
    let mirror = repos.path("mirror");
    check_case(
        "preflight_ok",
        &[
            "--canonical".into(),
            canonical.to_string_lossy().into_owned(),
            "--preflight".into(),
        ],
    );
    check_case(
        "preflight_blocked",
        &[
            "--canonical".into(),
            big.to_string_lossy().into_owned(),
            "--preflight".into(),
            "--limit-bytes".into(),
            "100".into(),
        ],
    );
    check_case(
        "preflight_pointer_ok",
        &[
            "--canonical".into(),
            pointer.to_string_lossy().into_owned(),
            "--preflight".into(),
            "--limit-bytes".into(),
            "100".into(),
        ],
    );
    check_case(
        "check_ok",
        &[
            "--canonical".into(),
            canonical.to_string_lossy().into_owned(),
            "--remote".into(),
            remote.to_string_lossy().into_owned(),
            "--check".into(),
        ],
    );
    check_case(
        "check_fail_missing_staging",
        &[
            "--canonical".into(),
            canonical.to_string_lossy().into_owned(),
            "--remote".into(),
            remote.to_string_lossy().into_owned(),
            "--check".into(),
            "--staging-ref".into(),
            "refs/heads/nope".into(),
        ],
    );
    let staging = recipe_doc.get_str("canonical_second").unwrap();
    let env = fixed_git_env("Test Author", "test@example.com");
    git(&remote, &["update-ref", "refs/tags/vtest", staging], &env);
    git(&remote, &["update-ref", "refs/heads/extra", staging], &env);
    check_case(
        "check_fail_tag_branch",
        &[
            "--canonical".into(),
            canonical.to_string_lossy().into_owned(),
            "--remote".into(),
            remote.to_string_lossy().into_owned(),
            "--check".into(),
        ],
    );
    git(&remote, &["update-ref", "-d", "refs/tags/vtest"], &env);
    git(&remote, &["update-ref", "-d", "refs/heads/extra"], &env);

    // Mirror map write parity and check output parity.
    let map_path = base.join("map.json");
    let write = run_bin(
        &bin("hf_mirror_map"),
        &[
            "--canonical",
            canonical.to_str().unwrap(),
            "--mirror",
            mirror.to_str().unwrap(),
            "--output",
            map_path.to_str().unwrap(),
        ],
        &repo(),
    );
    assert!(write.status.success(), "{}", combined(&write));
    assert_eq!(
        fs::read_to_string(&map_path).unwrap(),
        read_fixture("hf_mirror_map_expected.json")
    );
    let check = run_bin(
        &bin("hf_mirror_map"),
        &[
            "--canonical",
            canonical.to_str().unwrap(),
            "--mirror",
            mirror.to_str().unwrap(),
            "--check",
            map_path.to_str().unwrap(),
        ],
        &repo(),
    );
    assert!(check.status.success(), "{}", combined(&check));
    let (_, mirror_stdout, _) = expected_case("mirror_check");
    assert_eq!(String::from_utf8_lossy(&check.stdout), mirror_stdout);

    // Verify-direct delegates to native direct sync.
    let verify_direct = run_bin(
        &bin("hf_mirror_map"),
        &[
            "--canonical",
            canonical.to_str().unwrap(),
            "--remote",
            remote.to_str().unwrap(),
            "--verify-direct",
        ],
        &repo(),
    );
    assert!(
        verify_direct.status.success(),
        "{}",
        combined(&verify_direct)
    );
    assert!(String::from_utf8_lossy(&verify_direct.stdout).contains("direct-check OK"));

    // Fast-forward sync to a local bare remote (no network).
    git(&canonical, &["checkout", "-q", "staging"], &env);
    fs::write(canonical.join("c.txt"), "three").unwrap();
    git(&canonical, &["add", "c.txt"], &env);
    git(&canonical, &["commit", "-q", "-m", "third"], &env);
    let third = git(&canonical, &["rev-parse", "staging"], &env);
    let sync = run_bin(
        &bin("hf_direct_sync"),
        &[
            "--canonical",
            canonical.to_str().unwrap(),
            "--remote",
            remote.to_str().unwrap(),
            "--expect-main",
            recipe_doc.get_str("canonical_first").unwrap(),
            "--timeout",
            "60",
        ],
        &repo(),
    );
    assert!(sync.status.success(), "{}", combined(&sync));
    let remote_staging = git(&remote, &["rev-parse", "refs/heads/staging"], &env);
    assert_eq!(remote_staging, third);
    let sync_text = String::from_utf8_lossy(&sync.stdout);
    assert!(sync_text.contains("preflight OK"));
    assert!(sync_text.contains("verify OK"));
    let _ = fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------------------
// library_trust_guard
// ---------------------------------------------------------------------------

#[test]
fn library_trust_guard_matches_recorded_fixtures() {
    let root = repo();
    let fx = fixtures();
    let cleanlib = fx.join("guard/cleanlib");
    let lib = fx.join("guard/lib");
    let devlib = fx.join("guard/devlib");
    let dev_root = fx.join("guard_dev/repo");
    let object = dev_root.join("research/dev-corpus/object.bin");
    let statement = dev_root.join("research/dev-corpus/statement.txt");
    let manifest = dev_root.join("research/dev-corpus/manifest.json");
    let cases: [(&str, Vec<String>); 4] = [
        (
            "clean",
            vec![
                "--task".into(),
                "T.fixture".into(),
                "--arch".into(),
                "x86".into(),
                "--library-dir".into(),
                cleanlib.to_string_lossy().into_owned(),
                "--object".into(),
                object.to_string_lossy().into_owned(),
                "--statement".into(),
                statement.to_string_lossy().into_owned(),
                "--repo-root".into(),
                dev_root.to_string_lossy().into_owned(),
            ],
        ),
        (
            "marked",
            vec![
                "--task".into(),
                "T.fixture".into(),
                "--arch".into(),
                "x86".into(),
                "--library-dir".into(),
                lib.to_string_lossy().into_owned(),
                "--object".into(),
                object.to_string_lossy().into_owned(),
                "--statement".into(),
                statement.to_string_lossy().into_owned(),
                "--repo-root".into(),
                dev_root.to_string_lossy().into_owned(),
            ],
        ),
        (
            "dev_allow",
            vec![
                "--task".into(),
                "T.fixture".into(),
                "--arch".into(),
                "x86".into(),
                "--library-dir".into(),
                devlib.to_string_lossy().into_owned(),
                "--object".into(),
                object.to_string_lossy().into_owned(),
                "--statement".into(),
                statement.to_string_lossy().into_owned(),
                "--manifest".into(),
                manifest.to_string_lossy().into_owned(),
                "--allow-preloaded-image-dev-corpus".into(),
                "--repo-root".into(),
                dev_root.to_string_lossy().into_owned(),
            ],
        ),
        (
            "dev_reject_outside",
            vec![
                "--task".into(),
                "T.fixture".into(),
                "--arch".into(),
                "x86".into(),
                "--library-dir".into(),
                devlib.to_string_lossy().into_owned(),
                "--object".into(),
                object.to_string_lossy().into_owned(),
                "--statement".into(),
                statement.to_string_lossy().into_owned(),
                "--manifest".into(),
                manifest.to_string_lossy().into_owned(),
                "--allow-preloaded-image-dev-corpus".into(),
                "--repo-root".into(),
                root.to_string_lossy().into_owned(),
            ],
        ),
    ];
    for (name, args) in cases {
        let strings: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = run_bin(&bin("library_trust_guard"), &strings, &root);
        let rendered = format!(
            "rc={}\nSTDOUT:\n{}STDERR:\n{}",
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .replace(root.to_str().unwrap(), "<REPO>");
        assert_eq!(
            rendered,
            read_fixture(&format!("guard/{name}.txt")),
            "{name}"
        );
    }
}

// ---------------------------------------------------------------------------
// preserve_binaries
// ---------------------------------------------------------------------------

#[test]
fn preserve_binaries_matches_recorded_self_test_validation_and_builds_manifest() {
    let selftest = run_bin(&bin("preserve_binaries"), &["--self-test"], &repo());
    assert!(selftest.status.success(), "{}", combined(&selftest));
    assert_eq!(
        String::from_utf8_lossy(&selftest.stdout),
        read_fixture("preserve_selftest.txt")
    );

    let pb = fixtures().join("preserve");
    let store = pb.join("store");
    let mut rendered = String::new();
    for name in ["valid", "dishonest", "malformed_id"] {
        let (ok, problems) = tekmerion::tools::preserve_binaries::validate_manifest(
            &pb.join(format!("{name}.csv")),
            &pb,
            Some(&store),
        );
        let bool_text = if ok { "True" } else { "False" };
        rendered.push_str(&format!(
            "{name}: valid={bool_text} problems={}\n",
            gov_util::py_list_repr(&problems)
        ));
    }
    assert_eq!(rendered, read_fixture("preserve_validation.txt"));

    // Build a small manifest from a synthetic root, preserve and validate it.
    let root = scratch("preserve-build");
    fs::create_dir_all(root.join("target/debug")).unwrap();
    fs::write(root.join("target/debug/emit"), b"fake-emitter-bytes").unwrap();
    let emit_sha = tekmerion::tools::sha256::hex(b"fake-emitter-bytes");
    let census = root.join("research/axis-a/current-emission.csv");
    fs::create_dir_all(census.parent().unwrap()).unwrap();
    fs::write(
        &census,
        format!("task,emitter_sha256\narm.bignum_add.BIGNUM_ADD_CORRECT,{emit_sha}\n"),
    )
    .unwrap();
    let observations = root.join("research/axis-a/observations");
    fs::create_dir_all(&observations).unwrap();
    let store = root.join(".bench/historical-binaries");
    let rows = tekmerion::tools::preserve_binaries::build_manifest_with(
        &root,
        &observations,
        &census,
        &store,
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0][0], "emit");
    assert_eq!(rows[0][2], emit_sha);
    assert_eq!(rows[0][7], "yes");
    assert_eq!(rows[0][8], "yes");
    let manifest = root.join("manifest.csv");
    tekmerion::tools::preserve_binaries::write_manifest(&manifest, &rows).unwrap();
    let (ok, problems) =
        tekmerion::tools::preserve_binaries::validate_manifest(&manifest, &root, Some(&store));
    assert!(ok, "{problems:?}");
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------
// re_adjudicate
// ---------------------------------------------------------------------------

#[test]
fn re_adjudicate_refusal_fixture_gzip_parity_and_blocked_admission() {
    let base = scratch("re-adjudicate");
    let out = run_bin(
        &bin("re_adjudicate"),
        &[
            "--tasks",
            "definitely.not.accepted.TASK",
            "--out-dir",
            base.to_str().unwrap(),
        ],
        &repo(),
    );
    assert_eq!(out.status.code(), Some(1));
    let refusal_path = base.join("definitely__not__accepted__TASK/refusal.json");
    assert_eq!(
        fs::read_to_string(&refusal_path).unwrap(),
        read_fixture("radj/refusal_expected.json")
    );
    let index_text = fs::read_to_string(base.join("index.json")).unwrap();
    assert!(index_text.contains("\"schema\": \"bound-observation-index/v1\""));
    assert!(index_text.contains("definitely.not.accepted.TASK"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("refuse definitely.not.accepted.TASK: not-official-accepted"));
    assert!(stdout.contains("this_run 1"));

    // gzip.compress(data, 9) byte parity fixture.
    let input_hex = read_fixture("radj/gzip_input.hex");
    let expected_hex = read_fixture("radj/gzip_expected.hex");
    let input: Vec<u8> = (0..input_hex.trim().len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&input_hex.trim()[i..i + 2], 16).unwrap())
        .collect();
    let compressed = tekmerion::tools::re_adjudicate::gzip_compress(&input);
    let actual_hex: String = compressed.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(actual_hex, expected_hex.trim());

    // An existing observation cannot be admitted by Python; the native path
    // returns an explicit structured blocker and never invokes Python.
    let admit_out = scratch("re-adjudicate-admit");
    fs::create_dir_all(admit_out.join("sample")).unwrap();
    fs::write(
        admit_out.join("sample/observation.json"),
        "{\"task\":\"T.sample\",\"status\":\"checked\"}\n",
    )
    .unwrap();
    let admitted = run_bin(
        &bin("re_adjudicate"),
        &["--admit-only", "--out-dir", admit_out.to_str().unwrap()],
        &repo(),
    );
    assert_eq!(admitted.status.code(), Some(1));
    let text = combined(&admitted);
    assert!(text.contains("observations 1"));
    assert!(text.contains("admitted 0 refused 1"));
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&admit_out);
}

// ---------------------------------------------------------------------------
// strict_endpoint
// ---------------------------------------------------------------------------

#[test]
fn strict_endpoint_matches_recorded_self_test_and_ledger_fixtures() {
    let selftest = run_bin(&bin("strict_endpoint"), &["--self-test"], &repo());
    assert!(selftest.status.success(), "{}", combined(&selftest));
    assert_eq!(
        String::from_utf8_lossy(&selftest.stdout),
        read_fixture("strict_endpoint_selftest.txt")
    );
    let strict_dir = fixtures().join("strict");
    let cases: [(&str, Vec<String>); 4] = [
        (
            "ok",
            vec![
                "--target".into(),
                "T".into(),
                "--ledger".into(),
                strict_dir.join("mixed.json").to_string_lossy().into_owned(),
                "--control-ledger".into(),
                strict_dir
                    .join("control.json")
                    .to_string_lossy()
                    .into_owned(),
            ],
        ),
        (
            "ok_json",
            vec![
                "--target".into(),
                "T".into(),
                "--ledger".into(),
                strict_dir.join("mixed.json").to_string_lossy().into_owned(),
                "--control-ledger".into(),
                strict_dir
                    .join("control.json")
                    .to_string_lossy()
                    .into_owned(),
                "--json".into(),
            ],
        ),
        (
            "control_not_fire",
            vec![
                "--target".into(),
                "T".into(),
                "--ledger".into(),
                strict_dir
                    .join("ledger.json")
                    .to_string_lossy()
                    .into_owned(),
                "--control-ledger".into(),
                strict_dir
                    .join("control_bad.json")
                    .to_string_lossy()
                    .into_owned(),
            ],
        ),
        (
            "malformed",
            vec![
                "--target".into(),
                "T".into(),
                "--ledger".into(),
                strict_dir
                    .join("ledger.json")
                    .to_string_lossy()
                    .into_owned(),
                "--control-ledger".into(),
                strict_dir
                    .join("control_malformed.json")
                    .to_string_lossy()
                    .into_owned(),
            ],
        ),
    ];
    for (name, args) in cases {
        let strings: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = run_bin(&bin("strict_endpoint"), &strings, &repo());
        let rendered = format!(
            "rc={}\nSTDOUT:\n{}STDERR:\n{}",
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .replace(strict_dir.to_str().unwrap(), "<STRICT>");
        assert_eq!(
            rendered,
            read_fixture(&format!("strict/{name}.txt")),
            "{name}"
        );
    }
}

//! Ported `tools/test_hf_mirror_map.py` (T11.131.8c).
//!
//! The prototype's live `/tmp/hf-rebuild2` mirror comparison is external host
//! state, not a bounded committed fixture (the present clone is stale: 94 commits
//! versus 1771 canonical). The structural committed-map assertions and CLI
//! write/check/refusal behaviour are preserved on bounded synthetic git repos.

use std::fs;
use std::path::Path;

use tekmerion::tools::hf_mirror_map;

use crate::support::*;

fn map_path() -> std::path::PathBuf {
    repo_root().join("research/hf-mirror-map.json")
}

fn make_repo(path: &Path, subjects: &[&str], extra_message: Option<&str>, author: (&str, &str)) {
    fs::create_dir_all(path).unwrap();
    let env = fixed_git_env(author.0, author.1);
    git(path, &["init", "-q", "-b", "main"], &env);
    git(path, &["config", "user.name", author.0], &env);
    git(path, &["config", "user.email", author.1], &env);
    git(path, &["config", "commit.gpgsign", "false"], &env);
    let hooks = path.join(".git/no-hooks");
    fs::create_dir_all(&hooks).unwrap();
    git(
        path,
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
        &env,
    );
    for (index, subject) in subjects.iter().enumerate() {
        fs::write(path.join("file.txt"), format!("{index}\n")).unwrap();
        git(path, &["add", "file.txt"], &env);
        let message = if let Some(extra) = extra_message {
            if index + 1 == subjects.len() {
                format!("{subject}\n\n{extra}")
            } else {
                (*subject).to_string()
            }
        } else {
            (*subject).to_string()
        };
        let run = run_os(&["git", "commit", "-q", "-m", &message], path, &env);
        assert_eq!(run.code, 0, "git commit failed: {}", run.combined());
    }
    git(path, &["branch", "staging"], &env);
}

fn synthetic_pair(root: &Path, tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let canonical = root.join(format!("{tag}-canonical"));
    let mirror = root.join(format!("{tag}-mirror"));
    make_repo(
        &canonical,
        &["one", "two"],
        None,
        ("Test Author", "test@example.com"),
    );
    make_repo(
        &mirror,
        &["one", "two"],
        Some("Co-authored-by: Agent <a@example.com>"),
        ("Mirror Author", "mirror@example.com"),
    );
    (canonical, mirror)
}

fn cli_args(canonical: &Path, mirror: &Path, output: &Path) -> Vec<String> {
    vec![
        "--canonical".to_string(),
        canonical.to_string_lossy().into_owned(),
        "--mirror".to_string(),
        mirror.to_string_lossy().into_owned(),
        "--canonical-main-ref".to_string(),
        "refs/heads/main".to_string(),
        "--mirror-main-ref".to_string(),
        "refs/heads/main".to_string(),
        "--output".to_string(),
        output.to_string_lossy().into_owned(),
    ]
}

fn is_lower_hex40(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[test]
fn test_committed_map_structure() {
    let document = parse_j_file(&map_path());
    assert_eq!(j_str(&document, &["schema"]), "tekmerion.hf-mirror-map/1");
    assert_eq!(
        j_str(&document, &["decision_record"]),
        hf_mirror_map::DECISION_RECORD
    );
    assert_eq!(
        j_str(&document, &["generated_by"]),
        "tools/hf_mirror_map.py"
    );
    let pairs = j_arr(&document, &["pairs"]);
    assert_eq!(pairs.len() as i64, j_i64(&document, &["pairs_count"]));
    assert!(!pairs.is_empty());
    let canonical: std::collections::BTreeSet<String> = pairs
        .iter()
        .map(|pair| j_str(pair, &["canonical"]).to_string())
        .collect();
    let hf: std::collections::BTreeSet<String> = pairs
        .iter()
        .map(|pair| j_str(pair, &["hf"]).to_string())
        .collect();
    assert_eq!(canonical.len(), pairs.len());
    assert_eq!(hf.len(), pairs.len());
    for pair in pairs {
        assert!(is_lower_hex40(j_str(pair, &["canonical"])));
        assert!(is_lower_hex40(j_str(pair, &["hf"])));
    }
    let last = pairs.last().expect("non-empty pairs");
    assert_eq!(
        j_str(&document, &["mapped_through", "canonical"]),
        j_str(last, &["canonical"])
    );
    assert_eq!(
        j_str(&document, &["mapped_through", "hf"]),
        j_str(last, &["hf"])
    );
    assert!(j_bool(
        &document,
        &["main_mapping", "tree_equals_filtered_canonical_tree"]
    ));
}

#[test]
fn test_synthetic_map_generation_is_deterministic() {
    let tmp = TempDir::new("hf-deterministic");
    let (canonical, mirror) = synthetic_pair(tmp.path(), "pair");
    let first = hf_mirror_map::build_map(
        &canonical.to_string_lossy(),
        &mirror.to_string_lossy(),
        hf_mirror_map::DEFAULT_CANONICAL_STAGING_REF,
        hf_mirror_map::DEFAULT_MIRROR_STAGING_REF,
        hf_mirror_map::DEFAULT_CANONICAL_MAIN_REF,
        "refs/heads/main",
        None,
        None,
    )
    .expect("first build");
    let second = hf_mirror_map::build_map(
        &canonical.to_string_lossy(),
        &mirror.to_string_lossy(),
        hf_mirror_map::DEFAULT_CANONICAL_STAGING_REF,
        hf_mirror_map::DEFAULT_MIRROR_STAGING_REF,
        hf_mirror_map::DEFAULT_CANONICAL_MAIN_REF,
        "refs/heads/main",
        None,
        None,
    )
    .expect("second build");
    assert_eq!(first.text, second.text);
    assert_eq!(first.pairs_count, 2);
    assert!(first.tree_equals);
}

#[test]
fn test_synthetic_repos_cli_write_and_check() {
    let tmp = TempDir::new("hf-cli");
    let (canonical, mirror) = synthetic_pair(tmp.path(), "pair");
    let output = tmp.path().join("map.json");
    let args = cli_args(&canonical, &mirror, &output);
    let write = run_bin("hf_mirror_map", &args);
    assert_eq!(write.code, 0, "{}", write.combined());
    assert!(
        write.stdout.contains("hf_mirror_map: wrote"),
        "{}",
        write.stdout
    );
    assert!(
        write.stdout.contains("tree_equals=true"),
        "{}",
        write.stdout
    );
    assert!(write.stdout.contains("pairs=2"), "{}", write.stdout);
    let output_text = output.to_string_lossy().into_owned();
    let mut check_args = args
        .iter()
        .filter(|arg| *arg != "--output" && *arg != &output_text)
        .cloned()
        .collect::<Vec<_>>();
    check_args.push("--check".to_string());
    check_args.push(output_text.clone());
    let check = run_bin("hf_mirror_map", &check_args);
    assert_eq!(check.code, 0, "{}", check.combined());
    assert!(
        check.stdout.contains("hf_mirror_map: OK pairs=2"),
        "{}",
        check.stdout
    );
    assert!(
        check.stdout.contains("tree_equals=true"),
        "{}",
        check.stdout
    );
}

#[test]
fn test_count_mismatch_is_refused() {
    let tmp = TempDir::new("hf-count-mismatch");
    let canonical = tmp.path().join("canonical");
    let mirror = tmp.path().join("mirror");
    make_repo(
        &canonical,
        &["one", "two"],
        None,
        ("Test Author", "test@example.com"),
    );
    make_repo(&mirror, &["one"], None, ("Test Author", "test@example.com"));
    let error = hf_mirror_map::build_map(
        &canonical.to_string_lossy(),
        &mirror.to_string_lossy(),
        hf_mirror_map::DEFAULT_CANONICAL_STAGING_REF,
        hf_mirror_map::DEFAULT_MIRROR_STAGING_REF,
        hf_mirror_map::DEFAULT_CANONICAL_MAIN_REF,
        hf_mirror_map::DEFAULT_MIRROR_MAIN_REF,
        None,
        None,
    )
    .expect_err("count mismatch must refuse");
    assert!(error.contains("commit count mismatch"), "{error}");
}

#[test]
fn test_subject_mismatch_is_refused() {
    let tmp = TempDir::new("hf-subject-mismatch");
    let canonical = tmp.path().join("canonical");
    let mirror = tmp.path().join("mirror");
    make_repo(
        &canonical,
        &["one", "two"],
        None,
        ("Test Author", "test@example.com"),
    );
    make_repo(
        &mirror,
        &["one", "two-different"],
        None,
        ("Test Author", "test@example.com"),
    );
    let error = hf_mirror_map::build_map(
        &canonical.to_string_lossy(),
        &mirror.to_string_lossy(),
        hf_mirror_map::DEFAULT_CANONICAL_STAGING_REF,
        hf_mirror_map::DEFAULT_MIRROR_STAGING_REF,
        hf_mirror_map::DEFAULT_CANONICAL_MAIN_REF,
        hf_mirror_map::DEFAULT_MIRROR_MAIN_REF,
        None,
        None,
    )
    .expect_err("subject mismatch must refuse");
    assert!(error.contains("subject mismatch"), "{error}");
}

#[test]
fn test_matching_synthetic_repos_map() {
    let tmp = TempDir::new("hf-matching");
    let (canonical, mirror) = synthetic_pair(tmp.path(), "pair");
    let result = hf_mirror_map::build_map(
        &canonical.to_string_lossy(),
        &mirror.to_string_lossy(),
        hf_mirror_map::DEFAULT_CANONICAL_STAGING_REF,
        hf_mirror_map::DEFAULT_MIRROR_STAGING_REF,
        hf_mirror_map::DEFAULT_CANONICAL_MAIN_REF,
        "refs/heads/main",
        None,
        None,
    )
    .expect("matching repos map");
    let document = parse_j(&result.text);
    assert_eq!(j_i64(&document, &["pairs_count"]), 2);
    let pairs = j_arr(&document, &["pairs"]);
    assert_ne!(j_str(&pairs[0], &["canonical"]), j_str(&pairs[0], &["hf"]));
    assert!(j_bool(
        &document,
        &["main_mapping", "tree_equals_filtered_canonical_tree"]
    ));
    let _ = &result.document;
}

#[test]
fn test_corrupted_map_fails_check() {
    let tmp = TempDir::new("hf-corrupted");
    let (canonical, mirror) = synthetic_pair(tmp.path(), "pair");
    let output = tmp.path().join("map.json");
    let args = cli_args(&canonical, &mirror, &output);
    let write = run_bin("hf_mirror_map", &args);
    assert_eq!(write.code, 0, "{}", write.combined());
    let original = fs::read_to_string(&output).unwrap();
    let pairs_start = original.find("\"pairs\"").expect("pairs field present");
    let needle = "\"hf\": \"";
    let position = pairs_start
        + original[pairs_start..]
            .find(needle)
            .expect("hf field present")
        + needle.len();
    let corrupted = format!(
        "{}{}{}",
        &original[..position],
        "0".repeat(40),
        &original[position + 40..]
    );
    fs::write(&output, corrupted).unwrap();
    let output_text = output.to_string_lossy().into_owned();
    let mut check_args = args
        .iter()
        .filter(|arg| *arg != "--output" && *arg != &output_text)
        .cloned()
        .collect::<Vec<_>>();
    check_args.push("--check".to_string());
    check_args.push(output_text.clone());
    let check = run_bin("hf_mirror_map", &check_args);
    assert_ne!(check.code, 0, "{}", check.combined());
    assert!(check.stderr.contains("FAIL"), "{}", check.stderr);
}

#[test]
fn test_committed_map_file_is_bounded() {
    let size = fs::metadata(map_path()).unwrap().len();
    assert!(size > 0);
    assert!(size < 8 * 1024 * 1024);
}

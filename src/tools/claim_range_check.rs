//! Commit-range claim audit (T11.131.2a port of `tools/claim_range_check.py`).
//! **Not on the verdict path.**
//!
//! Audits every commit in `<base>..HEAD` (or since the latest `v*` tag, or all
//! reachable commits when no tag exists) by invoking a commit-subject checker
//! with `--repo <root> --commit <rev>`. Shallow clones are refused.
//!
//! Without `--checker`, the audit calls the native `commit_subject_check`
//! in-process (`run_cli_captured`), equivalent to the Python tool's default
//! sibling checker. The Rust port never invokes `tools/commit_subject_check.py`
//! (no Python at runtime): an explicit Python checker is refused, and
//! `--checker PATH` accepts a native executable with the same
//! `--repo/--commit` interface.

use crate::tools::commit_subject_check;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const DEFAULT_CHECKER: &str = "tools/commit_subject_check.py";

#[derive(Debug, Clone)]
struct GitOutput {
    rc: i32,
    stdout: String,
    #[allow(dead_code)]
    stderr: String,
}

fn git(root: &str, args: &[&str], check: bool) -> Result<GitOutput, String> {
    let mut argv = vec!["git".to_string(), "-C".to_string(), root.to_string()];
    argv.extend(args.iter().map(|arg| (*arg).to_string()));
    let output =
        subprocess::run(&argv, &SubprocessOptions::default()).map_err(|error| error.message)?;
    let rc = output.exit_code.unwrap_or(-1);
    let stdout = output.stdout_lossy();
    let stderr = output.stderr_lossy();
    if check && rc != 0 {
        return Err(format!(
            "git {} failed (rc={rc}): {}",
            args.join(" "),
            stderr.trim()
        ));
    }
    Ok(GitOutput { rc, stdout, stderr })
}

pub fn resolve_root(path: &str) -> Option<String> {
    match git(path, &["rev-parse", "--show-toplevel"], false) {
        Ok(out) if out.rc == 0 && !out.stdout.trim().is_empty() => {
            Some(out.stdout.trim().to_string())
        }
        _ => None,
    }
}

pub fn is_shallow(root: &str) -> bool {
    match git(root, &["rev-parse", "--is-shallow-repository"], false) {
        Ok(out) => out.rc == 0 && out.stdout.trim().eq_ignore_ascii_case("true"),
        Err(_) => false,
    }
}

pub fn latest_release_tag(root: &str) -> Option<String> {
    let out = git(
        root,
        &["describe", "--tags", "--abbrev=0", "--match", "v*"],
        false,
    )
    .ok()?;
    if out.rc != 0 {
        return None;
    }
    let tag = out.stdout.trim().to_string();
    if tag.is_empty() {
        None
    } else {
        Some(tag)
    }
}

pub fn resolve_rev(root: &str, rev: &str) -> Option<String> {
    let spec = format!("{rev}^{{commit}}");
    let out = git(root, &["rev-parse", "--verify", &spec], false).ok()?;
    if out.rc != 0 {
        return None;
    }
    let sha = out.stdout.trim().to_string();
    if sha.is_empty() {
        None
    } else {
        Some(sha)
    }
}

pub fn range_commits(root: &str, base: Option<&str>, head: &str) -> Result<Vec<String>, String> {
    let spec = match base {
        Some(base) => format!("{base}..{head}"),
        None => head.to_string(),
    };
    let out = git(root, &["rev-list", "--reverse", &spec], true)?;
    Ok(out
        .stdout
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

pub fn commit_subject(root: &str, rev: &str) -> String {
    match git(root, &["log", "-1", "--format=%s", rev], false) {
        Ok(out) if out.rc == 0 => out.stdout.trim().to_string(),
        _ => String::new(),
    }
}

fn run_checker(checker: &str, root: &str, rev: &str) -> Result<(i32, String), String> {
    let argv = vec![
        checker.to_string(),
        "--repo".to_string(),
        root.to_string(),
        "--commit".to_string(),
        rev.to_string(),
    ];
    let output =
        subprocess::run(&argv, &SubprocessOptions::default()).map_err(|error| error.message)?;
    Ok((
        output.exit_code.unwrap_or(-1),
        format!("{}{}", output.stdout_lossy(), output.stderr_lossy()),
    ))
}

pub fn refusal_reason(output: &str) -> Option<String> {
    for line in output.lines() {
        let stripped = line.trim();
        if let Some(rest) = stripped.strip_prefix("REFUSED ") {
            let _ = rest;
            if let Some((_, reason)) = stripped.split_once(' ') {
                return Some(reason.to_string());
            }
            return Some(String::new());
        }
    }
    None
}

pub struct Options {
    pub repo: String,
    pub base: Option<String>,
    pub head: String,
    pub since_tag: bool,
    pub checker: String,
    pub checker_explicit: bool,
}

/// Refusal reason for an explicitly requested checker, or `None` when the
/// default native checker or an existing native executable may run.
pub fn checker_refusal(checker: &str, explicit: bool) -> Option<String> {
    if !explicit {
        return None;
    }
    if checker.ends_with(".py") {
        return Some(format!(
            "refusing to invoke a Python checker ({checker}): the native commit_subject_check is used by default; pass --checker PATH with a native executable (same --repo/--commit interface)"
        ));
    }
    if !std::path::Path::new(checker).is_file() {
        return Some(format!("checker not found: {checker}"));
    }
    None
}

fn parse_args(argv: &[String]) -> Result<Options, String> {
    let mut options = Options {
        repo: ".".into(),
        base: None,
        head: "HEAD".into(),
        since_tag: false,
        checker: DEFAULT_CHECKER.into(),
        checker_explicit: false,
    };
    let mut index = 0;
    while index < argv.len() {
        let token = &argv[index];
        let take = |index: &mut usize, name: &str| -> Result<String, String> {
            *index += 1;
            if *index >= argv.len() {
                Err(format!("{name} requires a value"))
            } else {
                Ok(argv[*index].clone())
            }
        };
        match token.as_str() {
            "--repo" => options.repo = take(&mut index, "--repo")?,
            "--base" => options.base = Some(take(&mut index, "--base")?),
            "--head" => options.head = take(&mut index, "--head")?,
            "--since-tag" => options.since_tag = true,
            "--checker" => {
                options.checker = take(&mut index, "--checker")?;
                options.checker_explicit = true;
            }
            other => return Err(format!("unrecognized argument {other}")),
        }
        index += 1;
    }
    Ok(options)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let options = match parse_args(argv) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("claim_range_check: {error}");
            return 2;
        }
    };
    let Some(root) = resolve_root(&options.repo) else {
        eprintln!("claim_range_check: not a git repository: {}", options.repo);
        return 2;
    };
    if is_shallow(&root) {
        eprintln!(
            "claim_range_check: refusing to audit a shallow clone: the commit range is incomplete."
        );
        eprintln!("  CI must check out full history: actions/checkout@v4 with fetch-depth: 0.");
        eprintln!(
            "  Locally, run `git fetch --unshallow` (or `git fetch --deepen=<n>`) and retry."
        );
        return 2;
    }
    if let Some(reason) = checker_refusal(&options.checker, options.checker_explicit) {
        eprintln!("claim_range_check: {reason}");
        return 2;
    }
    let Some(head_sha) = resolve_rev(&root, &options.head) else {
        eprintln!("claim_range_check: no such commit: {}", options.head);
        return 2;
    };
    if options.base.is_some() && options.since_tag {
        eprintln!("claim_range_check: give either --base or --since-tag, not both");
        return 2;
    }
    let (base_sha, base_label, base_basis);
    if let Some(base) = &options.base {
        let Some(sha) = resolve_rev(&root, base) else {
            eprintln!("claim_range_check: no such baseline: {base}");
            return 2;
        };
        base_sha = Some(sha);
        base_label = Some(base.clone());
        base_basis = format!("since {base}");
    } else {
        match latest_release_tag(&root) {
            None => {
                base_sha = None;
                base_label = None;
                base_basis = "no release tag; audited all reachable commits".to_string();
            }
            Some(tag) => {
                let Some(sha) = resolve_rev(&root, &tag) else {
                    eprintln!("claim_range_check: cannot resolve tag: {tag}");
                    return 2;
                };
                base_sha = Some(sha);
                base_basis = format!("since {tag}");
                base_label = Some(tag);
            }
        }
    }
    let commits = match range_commits(&root, base_sha.as_deref(), &head_sha) {
        Ok(commits) => commits,
        Err(error) => {
            eprintln!("claim_range_check: {error}");
            return 2;
        }
    };
    let mut failures: Vec<String> = Vec::new();
    for rev in &commits {
        let subject = commit_subject(&root, rev);
        let (rc, combined) = if options.checker_explicit {
            match run_checker(&options.checker, &root, rev) {
                Ok(result) => result,
                Err(error) => {
                    eprintln!("claim_range_check: checker could not run: {error}");
                    return 2;
                }
            }
        } else {
            commit_subject_check::run_cli_captured(&[
                "--repo".to_string(),
                root.clone(),
                "--commit".to_string(),
                rev.clone(),
            ])
        };
        if rc == 0 {
            println!("ok   {}  {subject}", short(rev));
            continue;
        }
        let reason = refusal_reason(&combined).unwrap_or_else(|| format!("checker-exit-{rc}"));
        failures.push(rev.clone());
        println!("FAIL {}  {subject}", short(rev));
        let mut printed_reason = false;
        for line in combined.lines() {
            let stripped = line.trim();
            if stripped.is_empty() {
                continue;
            }
            printed_reason = printed_reason || stripped.starts_with("REFUSED ");
            println!("     {stripped}");
        }
        if !printed_reason {
            println!("     refusal: {reason}");
        }
    }
    if base_label.is_some() {
        println!("checked {} commit(s) {base_basis}", commits.len());
    } else {
        println!("checked {} commit(s) ({base_basis})", commits.len());
    }
    if !failures.is_empty() {
        println!(
            "FAIL: {} commit(s) refused: {}",
            failures.len(),
            failures
                .iter()
                .map(|rev| short(rev))
                .collect::<Vec<_>>()
                .join(" ")
        );
        return 1;
    }
    println!("PASS");
    0
}

fn short(rev: &str) -> &str {
    &rev[..rev.len().min(12)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusal_reason_extracts_the_first_refused_line() {
        let text = "note\n  REFUSED subject-claim-without-verdict\nother";
        assert_eq!(
            refusal_reason(text),
            Some("subject-claim-without-verdict".to_string())
        );
        assert_eq!(refusal_reason("all good"), None);
    }

    #[test]
    fn default_checker_is_native_and_explicit_py_checker_is_refused() {
        assert!(DEFAULT_CHECKER.ends_with(".py"));
        assert!(checker_refusal(DEFAULT_CHECKER, false).is_none());
        let refused = checker_refusal("tools/commit_subject_check.py", true).unwrap();
        assert!(refused.contains("refusing to invoke a Python checker"));
        assert!(checker_refusal("/nonexistent/checker", true)
            .unwrap()
            .contains("checker not found"));
    }
}

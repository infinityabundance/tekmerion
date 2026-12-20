//! `hf_direct_sync` — direct canonical-ref sync and verification for Hugging
//! Face (T11.131.5 port of `tools/hf_direct_sync.py`). Fixture-testable with
//! local bare repositories; no network is used by the tests.
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::tools::gov_util::{self, py_list_repr, py_option_str, splitlines_py};
use crate::tools::subprocess::{self, SubprocessOptions};

pub const DEFAULT_REMOTE: &str = "huggingface";
pub const DEFAULT_STAGING_REF: &str = "refs/heads/staging";
pub const DEFAULT_MAIN_REF: &str = "refs/heads/main";
pub const HF_MAX_NON_LFS_BYTES: i64 = 10 * 1024 * 1024;
pub const ALLOWED_HEAD_REFS: [&str; 2] = [DEFAULT_MAIN_REF, DEFAULT_STAGING_REF];
pub const LFS_POINTER_PREFIX: &[u8] = b"version https://git-lfs.github.com/spec/v1";

fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

struct ProcResult {
    returncode: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn run_process(
    args: &[String],
    cwd: &str,
    timeout: Option<i64>,
    input: Option<&[u8]>,
) -> Result<ProcResult, String> {
    if let Some(input) = input {
        let mut command = Command::new(&args[0]);
        command.args(&args[1..]);
        command.current_dir(cwd);
        command.stdin(Stdio::piped());
        command.stdout(Stdio::piped());
        command.stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .map_err(|error| format!("cannot start {}: {error}", args[0]))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(input);
        }
        let output = child
            .wait_with_output()
            .map_err(|error| format!("cannot wait for {}: {error}", args[0]))?;
        return Ok(ProcResult {
            returncode: output.status.code().unwrap_or(-1),
            stdout: output.stdout,
            stderr: output.stderr,
        });
    }
    let output = subprocess::run(
        args,
        &SubprocessOptions {
            cwd: Some(PathBuf::from(cwd)),
            timeout_ms: timeout.map(|seconds| (seconds.max(0) as u64) * 1000),
            max_output_bytes: 64 * 1024 * 1024,
            new_process_group: true,
            stdin_null: true,
            ..SubprocessOptions::default()
        },
    )
    .map_err(|error| error.message)?;
    if output.timed_out {
        return Err(format!("command timed out: {}", args.join(" ")));
    }
    Ok(ProcResult {
        returncode: output.exit_code.unwrap_or(-1),
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

fn git_text(repo: &str, args: &[&str], timeout: Option<i64>) -> Result<String, String> {
    let mut argv = vec![
        "git".to_string(),
        "--no-optional-locks".to_string(),
        "-C".to_string(),
        repo.to_string(),
    ];
    argv.extend(args.iter().map(|arg| (*arg).to_string()));
    let result = run_process(&argv, repo, timeout, None)?;
    if result.returncode != 0 {
        let stderr = String::from_utf8_lossy(&result.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&result.stdout).trim().to_string();
        let detail = if stderr.is_empty() { stdout } else { stderr };
        return Err(format!("git {} failed in {repo}: {detail}", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&result.stdout).into_owned())
}

pub fn resolve_ref(repo: &str, reference: &str) -> Result<String, String> {
    let value = git_text(repo, &["rev-parse", "--verify", reference], None)?
        .trim()
        .to_string();
    let valid = value.len() == 40
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !valid {
        return Err(format!(
            "unexpected object id for {reference} in {repo}: {}",
            gov_util::py_repr(&value)
        ));
    }
    Ok(value)
}

pub fn is_lfs_pointer_bytes(data: &[u8]) -> bool {
    data.starts_with(LFS_POINTER_PREFIX)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blob {
    pub oid: String,
    pub size: i64,
    pub path: String,
}

pub fn find_oversized_non_lfs_blobs(
    repo: &str,
    reference: &str,
    limit: i64,
) -> Result<Vec<Blob>, String> {
    let listing = git_text(repo, &["rev-list", "--objects", reference], None)?;
    let mut entries: Vec<(String, String)> = Vec::new();
    for line in splitlines_py(&listing) {
        let mut parts = line.splitn(2, ' ');
        let Some(oid) = parts.next() else {
            continue;
        };
        if oid.is_empty() {
            continue;
        }
        let path = parts.next().unwrap_or("").to_string();
        entries.push((oid.to_string(), path));
    }
    if entries.is_empty() {
        return Err(format!("no objects reachable from {reference} in {repo}"));
    }
    let mut order: Vec<String> = Vec::new();
    let mut unique: BTreeMap<String, String> = BTreeMap::new();
    for (oid, path) in entries {
        if !unique.contains_key(&oid) {
            order.push(oid.clone());
        }
        unique.insert(oid, path);
    }
    let payload: String = order
        .iter()
        .map(|oid| format!("{oid}\n"))
        .collect::<Vec<_>>()
        .join("");
    let batch_args = vec![
        "git".to_string(),
        "--no-optional-locks".to_string(),
        "-C".to_string(),
        repo.to_string(),
        "cat-file".to_string(),
        "--batch-check=%(objecttype) %(objectsize) %(objectname)".to_string(),
    ];
    let proc = run_process(&batch_args, repo, None, Some(payload.as_bytes()))?;
    if proc.returncode != 0 {
        return Err(format!(
            "git cat-file --batch-check failed: {}",
            String::from_utf8_lossy(&proc.stderr).trim()
        ));
    }
    let mut oversized = Vec::new();
    for line in splitlines_py(&String::from_utf8_lossy(&proc.stdout)) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() != 3 || fields[0] != "blob" {
            continue;
        }
        let size: i64 = fields[1].parse().unwrap_or(0);
        let oid = fields[2].to_string();
        if size <= limit {
            continue;
        }
        let content_args = vec![
            "git".to_string(),
            "--no-optional-locks".to_string(),
            "-C".to_string(),
            repo.to_string(),
            "cat-file".to_string(),
            "blob".to_string(),
            oid.clone(),
        ];
        let content = run_process(&content_args, repo, None, None)?;
        if content.returncode != 0 {
            return Err(format!("cannot read blob {oid}"));
        }
        if is_lfs_pointer_bytes(&content.stdout) {
            continue;
        }
        oversized.push(Blob {
            oid: oid.clone(),
            size,
            path: unique.get(&oid).cloned().unwrap_or_default(),
        });
    }
    oversized.sort_by(|a, b| {
        b.size
            .cmp(&a.size)
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.oid.cmp(&b.oid))
    });
    Ok(oversized)
}

#[derive(Debug, Clone)]
pub struct PreflightResult {
    pub repo: String,
    pub staging_ref: String,
    pub staging: String,
    pub limit_bytes: i64,
    pub oversized_non_lfs: Vec<Blob>,
    pub ok: bool,
}

pub fn preflight(repo: &str, staging_ref: &str, limit: i64) -> Result<PreflightResult, String> {
    let staging = resolve_ref(repo, staging_ref)?;
    let oversized = find_oversized_non_lfs_blobs(repo, staging_ref, limit)?;
    let ok = oversized.is_empty();
    Ok(PreflightResult {
        repo: repo.to_string(),
        staging_ref: staging_ref.to_string(),
        staging,
        limit_bytes: limit,
        oversized_non_lfs: oversized,
        ok,
    })
}

type RefList = Vec<(String, String)>;

pub fn parse_remote_refs(output: &str) -> Result<(RefList, RefList, RefList), String> {
    let mut heads = Vec::new();
    let mut tags = Vec::new();
    let mut other = Vec::new();
    for line in splitlines_py(output) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, '\t');
        let sha = parts.next().unwrap_or("");
        let Some(reference) = parts.next() else {
            return Err(format!(
                "unparseable ls-remote line: {}",
                gov_util::py_repr(line)
            ));
        };
        if reference == "HEAD" {
            continue;
        }
        if reference.starts_with("refs/heads/") {
            heads.push((sha.to_string(), reference.to_string()));
        } else if reference.starts_with("refs/tags/") {
            tags.push((sha.to_string(), reference.to_string()));
        } else {
            other.push((sha.to_string(), reference.to_string()));
        }
    }
    Ok((heads, tags, other))
}

pub fn ls_remote(
    remote: &str,
    repo: &str,
    timeout: Option<i64>,
) -> Result<(RefList, RefList, RefList), String> {
    let args = vec![
        "git".to_string(),
        "--no-optional-locks".to_string(),
        "ls-remote".to_string(),
        remote.to_string(),
    ];
    let result = run_process(&args, repo, timeout, None)?;
    if result.returncode != 0 {
        return Err(format!(
            "git ls-remote {remote} failed: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    parse_remote_refs(&String::from_utf8_lossy(&result.stdout))
}

#[derive(Debug, Clone)]
pub struct VerifyResult {
    pub canonical_staging: String,
    pub remote_staging: Option<String>,
    pub remote_main: Option<String>,
    pub heads: RefList,
    pub tags: RefList,
    pub other: RefList,
    pub ok: bool,
    pub errors: Vec<String>,
}

pub fn verify_remote(
    repo: &str,
    remote: &str,
    staging_ref: &str,
    main_ref: &str,
    expect_main: Option<&str>,
    timeout: Option<i64>,
) -> Result<VerifyResult, String> {
    let canonical_staging = resolve_ref(repo, staging_ref)?;
    let (heads, tags, other) = ls_remote(remote, repo, timeout)?;
    let mut head_map: BTreeMap<String, String> = BTreeMap::new();
    for (sha, reference) in &heads {
        head_map.insert(reference.clone(), sha.clone());
    }
    let mut tag_map: BTreeMap<String, String> = BTreeMap::new();
    for (sha, reference) in &tags {
        tag_map.insert(reference.clone(), sha.clone());
    }
    let mut errors = Vec::new();
    let remote_staging = head_map.get(staging_ref).cloned();
    if remote_staging.as_deref() != Some(canonical_staging.as_str()) {
        errors.push(format!(
            "staging hash mismatch: canonical {canonical_staging} != remote {}",
            py_option_str(remote_staging.as_deref())
        ));
    }
    if !tags.is_empty() {
        let keys: Vec<String> = tag_map.keys().cloned().collect();
        errors.push(format!(
            "remote has {} tag(s): {}",
            tags.len(),
            py_list_repr(&keys)
        ));
    }
    if !other.is_empty() {
        let refs: Vec<String> = other
            .iter()
            .map(|(_, reference)| reference.clone())
            .collect();
        let mut sorted_refs = refs.clone();
        sorted_refs.sort();
        errors.push(format!(
            "remote has unexpected refs: {}",
            py_list_repr(&sorted_refs)
        ));
    }
    let mut unexpected: Vec<String> = head_map
        .keys()
        .filter(|reference| !ALLOWED_HEAD_REFS.contains(&reference.as_str()))
        .cloned()
        .collect();
    unexpected.sort();
    if !unexpected.is_empty() {
        errors.push(format!(
            "remote has unexpected branches: {}",
            py_list_repr(&unexpected)
        ));
    }
    let mut missing: Vec<String> = ALLOWED_HEAD_REFS
        .iter()
        .filter(|reference| !head_map.contains_key(**reference))
        .map(|reference| (*reference).to_string())
        .collect();
    missing.sort();
    if !missing.is_empty() {
        errors.push(format!(
            "remote is missing branches: {}",
            py_list_repr(&missing)
        ));
    }
    if let Some(expected) = expect_main {
        let actual = head_map.get(main_ref).map(String::as_str);
        if actual != Some(expected) {
            errors.push(format!(
                "main hash mismatch: expected {expected}, remote {}",
                py_option_str(actual)
            ));
        }
    }
    let mut sorted_heads: Vec<(String, String)> = head_map
        .iter()
        .map(|(reference, sha)| (reference.clone(), sha.clone()))
        .collect();
    sorted_heads.sort();
    let mut sorted_tags: Vec<(String, String)> = tag_map
        .iter()
        .map(|(reference, sha)| (reference.clone(), sha.clone()))
        .collect();
    sorted_tags.sort();
    let mut sorted_other = other.clone();
    sorted_other.sort();
    let ok = errors.is_empty();
    Ok(VerifyResult {
        canonical_staging,
        remote_staging,
        remote_main: head_map.get(main_ref).cloned(),
        heads: sorted_heads,
        tags: sorted_tags,
        other: sorted_other,
        ok,
        errors,
    })
}

pub fn build_push_command(
    remote: &str,
    staging_ref: &str,
    old_remote_staging: Option<&str>,
    transition_force: bool,
) -> Result<Vec<String>, String> {
    let refspec = format!("{staging_ref}:{staging_ref}");
    let mut cmd = vec![
        "git".to_string(),
        "--no-optional-locks".to_string(),
        "push".to_string(),
    ];
    if transition_force {
        let Some(old) = old_remote_staging.filter(|value| !value.is_empty()) else {
            return Err("--transition-force requires --expect-old-staging <sha>".to_string());
        };
        cmd.push(format!("--force-with-lease={staging_ref}:{old}"));
    }
    cmd.push(remote.to_string());
    cmd.push(refspec);
    Ok(cmd)
}

#[derive(Debug, Clone)]
pub struct SyncResult {
    pub push_output: String,
    pub preflight: PreflightResult,
    pub verification: VerifyResult,
}

#[allow(clippy::too_many_arguments)]
pub fn sync(
    repo: &str,
    remote: &str,
    staging_ref: &str,
    transition_force: bool,
    expect_old_staging: Option<&str>,
    expect_main: Option<&str>,
    limit_bytes: i64,
    timeout: Option<i64>,
) -> Result<SyncResult, String> {
    let pre = preflight(repo, staging_ref, limit_bytes)?;
    if !pre.ok {
        let details = pre
            .oversized_non_lfs
            .iter()
            .map(|item| format!("{} ({} bytes, {})", item.path, item.size, item.oid))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "HF direct push blocked by non-LFS blob(s) larger than {} bytes: {details}; do not rewrite canonical history or replay the mirror",
            pre.limit_bytes
        ));
    }
    let (heads, _tags, _other) = ls_remote(remote, repo, timeout)?;
    let mut head_map: BTreeMap<String, String> = BTreeMap::new();
    for (sha, reference) in &heads {
        head_map.insert(reference.clone(), sha.clone());
    }
    let remote_staging = head_map.get(staging_ref).cloned();
    if transition_force {
        let Some(expected_old) = expect_old_staging.filter(|value| !value.is_empty()) else {
            return Err("--transition-force requires --expect-old-staging <sha>".to_string());
        };
        if remote_staging.as_deref() != Some(expected_old) {
            return Err(format!(
                "lease precondition failed: remote staging {} != expected {expected_old}",
                py_option_str(remote_staging.as_deref())
            ));
        }
    } else if let Some(remote_sha) = &remote_staging {
        let probe = run_process(
            &vec![
                "git".to_string(),
                "--no-optional-locks".to_string(),
                "-C".to_string(),
                repo.to_string(),
                "cat-file".to_string(),
                "-e".to_string(),
                format!("{remote_sha}^{{commit}}"),
            ],
            repo,
            None,
            None,
        )?;
        if probe.returncode == 0 {
            let staging = resolve_ref(repo, staging_ref)?;
            let merge = run_process(
                &vec![
                    "git".to_string(),
                    "--no-optional-locks".to_string(),
                    "-C".to_string(),
                    repo.to_string(),
                    "merge-base".to_string(),
                    "--is-ancestor".to_string(),
                    remote_sha.clone(),
                    staging,
                ],
                repo,
                None,
                None,
            )?;
            if merge.returncode != 0 {
                return Err(
                    "non-fast-forward staging push requires explicit --transition-force --expect-old-staging <sha>"
                        .to_string(),
                );
            }
        }
    }
    let cmd = build_push_command(
        remote,
        staging_ref,
        remote_staging.as_deref(),
        transition_force,
    )?;
    let pushed = run_process(&cmd, repo, timeout, None)?;
    let mut output_bytes = pushed.stdout.clone();
    output_bytes.extend_from_slice(&pushed.stderr);
    let output = String::from_utf8_lossy(&output_bytes).into_owned();
    if pushed.returncode != 0 {
        return Err(format!("push failed (rc={}):\n{output}", pushed.returncode));
    }
    let verification = verify_remote(
        repo,
        remote,
        staging_ref,
        DEFAULT_MAIN_REF,
        expect_main,
        timeout,
    )?;
    Ok(SyncResult {
        push_output: output,
        preflight: pre,
        verification,
    })
}

pub fn format_preflight(result: &PreflightResult) -> String {
    if result.ok {
        return format!(
            "hf_direct_sync: preflight OK staging={} limit_bytes={} oversized_non_lfs=0",
            result.staging, result.limit_bytes
        );
    }
    let first = &result.oversized_non_lfs[0];
    format!(
        "hf_direct_sync: preflight BLOCKED staging={} limit_bytes={} oversized_non_lfs={} largest={} size={} oid={}",
        result.staging,
        result.limit_bytes,
        result.oversized_non_lfs.len(),
        first.path,
        first.size,
        first.oid
    )
}

pub fn format_verify(result: &VerifyResult) -> String {
    if result.ok {
        let refs: Vec<String> = result
            .heads
            .iter()
            .map(|(_, reference)| reference.clone())
            .collect();
        return format!(
            "hf_direct_sync: verify OK canonical_staging={} remote_staging={} remote_main={} heads={} tags=0",
            result.canonical_staging,
            py_option_str(result.remote_staging.as_deref()),
            py_option_str(result.remote_main.as_deref()),
            py_list_repr(&refs)
        );
    }
    format!(
        "hf_direct_sync: verify FAIL canonical_staging={} remote_staging={} remote_main={} errors={}",
        result.canonical_staging,
        py_option_str(result.remote_staging.as_deref()),
        py_option_str(result.remote_main.as_deref()),
        result.errors.join(" | ")
    )
}

struct CliArgs {
    canonical: String,
    remote: String,
    staging_ref: String,
    main_ref: String,
    expect_main: Option<String>,
    limit_bytes: i64,
    timeout: i64,
    transition_force: bool,
    expect_old_staging: Option<String>,
    check: bool,
    preflight: bool,
}

fn parse_cli(args: &[String]) -> Result<CliArgs, i32> {
    let mut parsed = CliArgs {
        canonical: default_root().to_string_lossy().into_owned(),
        remote: DEFAULT_REMOTE.to_string(),
        staging_ref: DEFAULT_STAGING_REF.to_string(),
        main_ref: DEFAULT_MAIN_REF.to_string(),
        expect_main: None,
        limit_bytes: HF_MAX_NON_LFS_BYTES,
        timeout: 900,
        transition_force: false,
        expect_old_staging: None,
        check: false,
        preflight: false,
    };
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--transition-force" {
            parsed.transition_force = true;
            i += 1;
            continue;
        }
        if arg == "--check" {
            parsed.check = true;
            i += 1;
            continue;
        }
        if arg == "--preflight" {
            parsed.preflight = true;
            i += 1;
            continue;
        }
        if arg == "-h" || arg == "--help" {
            println!("usage: hf_direct_sync [--canonical DIR] [--remote REMOTE] [--check|--preflight] ...");
            return Err(0);
        }
        if !arg.starts_with("--") {
            eprintln!("hf_direct_sync: error: unrecognized arguments: {arg}");
            return Err(2);
        }
        if i + 1 >= args.len() {
            eprintln!("hf_direct_sync: error: argument {arg}: expected one argument");
            return Err(2);
        }
        let value = args[i + 1].clone();
        match arg {
            "--canonical" => parsed.canonical = value,
            "--remote" => parsed.remote = value,
            "--staging-ref" => parsed.staging_ref = value,
            "--main-ref" => parsed.main_ref = value,
            "--expect-main" => parsed.expect_main = Some(value),
            "--expect-old-staging" => parsed.expect_old_staging = Some(value),
            "--limit-bytes" => match value.parse() {
                Ok(number) => parsed.limit_bytes = number,
                Err(_) => {
                    eprintln!("hf_direct_sync: error: --limit-bytes must be an integer");
                    return Err(2);
                }
            },
            "--timeout" => match value.parse() {
                Ok(number) => parsed.timeout = number,
                Err(_) => {
                    eprintln!("hf_direct_sync: error: --timeout must be an integer");
                    return Err(2);
                }
            },
            other => {
                eprintln!("hf_direct_sync: error: unrecognized arguments: {other}");
                return Err(2);
            }
        }
        i += 2;
    }
    Ok(parsed)
}

pub fn run_cli(args: &[String]) -> i32 {
    let parsed = match parse_cli(args) {
        Ok(value) => value,
        Err(code) => return code,
    };
    let result = (|| -> Result<i32, String> {
        if parsed.check {
            let result = verify_remote(
                &parsed.canonical,
                &parsed.remote,
                &parsed.staging_ref,
                &parsed.main_ref,
                parsed.expect_main.as_deref(),
                Some(parsed.timeout),
            )?;
            println!("{}", format_verify(&result));
            return Ok(if result.ok { 0 } else { 1 });
        }
        if parsed.preflight {
            let result = preflight(&parsed.canonical, &parsed.staging_ref, parsed.limit_bytes)?;
            println!("{}", format_preflight(&result));
            if !result.ok {
                for item in &result.oversized_non_lfs {
                    println!(
                        "hf_direct_sync: blocker path={} size={} oid={}",
                        item.path, item.size, item.oid
                    );
                }
            }
            return Ok(if result.ok { 0 } else { 2 });
        }
        let result = sync(
            &parsed.canonical,
            &parsed.remote,
            &parsed.staging_ref,
            parsed.transition_force,
            parsed.expect_old_staging.as_deref(),
            parsed.expect_main.as_deref(),
            parsed.limit_bytes,
            Some(parsed.timeout),
        )?;
        println!("{}", result.push_output.trim_end());
        println!("{}", format_preflight(&result.preflight));
        println!("{}", format_verify(&result.verification));
        Ok(if result.verification.ok { 0 } else { 1 })
    })();
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("hf_direct_sync: FAIL: {error}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_remote_refs_into_heads_tags_and_other() {
        let output = "1111111111111111111111111111111111111111\tHEAD\n\
                        2222222222222222222222222222222222222222\trefs/heads/main\n\
                        3333333333333333333333333333333333333333\trefs/heads/staging\n\
                        4444444444444444444444444444444444444444\trefs/tags/v1\n\
                        5555555555555555555555555555555555555555\trefs/pull/1/head\n";
        let (heads, tags, other) = parse_remote_refs(output).unwrap();
        assert_eq!(heads.len(), 2);
        assert_eq!(heads[0].1, "refs/heads/main");
        assert_eq!(
            tags,
            vec![(
                "4444444444444444444444444444444444444444".into(),
                "refs/tags/v1".into()
            )]
        );
        assert_eq!(
            other,
            vec![(
                "5555555555555555555555555555555555555555".into(),
                "refs/pull/1/head".into()
            )]
        );
    }

    #[test]
    fn build_push_command_requires_lease_for_forced_transition() {
        let cmd = build_push_command("huggingface", "refs/heads/staging", None, false).unwrap();
        assert_eq!(
            cmd,
            vec![
                "git",
                "--no-optional-locks",
                "push",
                "huggingface",
                "refs/heads/staging:refs/heads/staging"
            ]
        );
        let cmd = build_push_command(
            "huggingface",
            "refs/heads/staging",
            Some(&"a".repeat(40)),
            true,
        )
        .unwrap();
        assert_eq!(
            cmd[3],
            format!("--force-with-lease=refs/heads/staging:{}", "a".repeat(40))
        );
        assert!(build_push_command("huggingface", "refs/heads/staging", None, true).is_err());
    }
}

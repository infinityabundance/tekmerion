//! `commit_attribution` — enforce the commit-trailer policy and deterministic
//! mirror filtering (T11.131.5 port of `tools/commit_attribution.py`).
//! **Not on the verdict path.**

use std::fs;
use std::io::Write;

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::tools::gov_util::{self, splitlines_keepends_bytes, splitlines_py};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn is_trailer_line(bare: &[u8]) -> bool {
    let mut i = 0usize;
    while i < bare.len() && (bare[i] == b' ' || bare[i] == b'\t') {
        i += 1;
    }
    let prefix = b"co-authored-by";
    if bare.len() < i + prefix.len() {
        return false;
    }
    if !bare[i..i + prefix.len()].eq_ignore_ascii_case(prefix) {
        return false;
    }
    i += prefix.len();
    while i < bare.len() && (bare[i] == b' ' || bare[i] == b'\t') {
        i += 1;
    }
    i < bare.len() && bare[i] == b':'
}

fn bare_line(line: &[u8]) -> &[u8] {
    let mut end = line.len();
    while end > 0 && (line[end - 1] == b'\r' || line[end - 1] == b'\n') {
        end -= 1;
    }
    &line[..end]
}

pub fn forbidden_trailers(message: &str) -> Vec<(usize, String)> {
    splitlines_py(message)
        .iter()
        .enumerate()
        .filter(|(_, line)| is_trailer_line(line.as_bytes()))
        .map(|(index, line)| (index + 1, (*line).to_string()))
        .collect()
}

pub fn check_message(message: &str) -> Vec<(usize, String)> {
    forbidden_trailers(message)
}

pub fn filter_mirror_message(message: &str) -> String {
    let mut kept = Vec::new();
    for line in splitlines_py_keepends_str(message) {
        if is_trailer_line(bare_line(line.as_bytes())) {
            continue;
        }
        kept.push(line);
    }
    kept.concat()
}

fn splitlines_py_keepends_str(text: &str) -> Vec<&str> {
    crate::tools::gov_util::splitlines_keepends_py(text)
}

pub fn filter_mirror_message_bytes(message: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for line in splitlines_keepends_bytes(message) {
        if is_trailer_line(bare_line(line)) {
            continue;
        }
        out.extend_from_slice(line);
    }
    out
}

fn run_git(
    git_dir: Option<&str>,
    args: &[String],
    input: Option<&[u8]>,
    envs: &[(String, String)],
) -> Result<(i32, Vec<u8>, Vec<u8>), String> {
    let mut command = Command::new("git");
    if let Some(dir) = git_dir {
        command.arg(format!("--git-dir={dir}"));
    }
    command.arg("--no-pager");
    command.args(args);
    command.stdin(if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    command.stdout(Stdio::piped());
    command.stderr(Stdio::piped());
    for (key, value) in envs {
        command.env(key, value);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("cannot start git: {error}"))?;
    if let Some(bytes) = input {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(bytes);
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("cannot wait for git: {error}"))?;
    Ok((
        output.status.code().unwrap_or(-1),
        output.stdout,
        output.stderr,
    ))
}

fn git_checked(
    git_dir: Option<&str>,
    args: &[&str],
    input: Option<&[u8]>,
    envs: &[(String, String)],
) -> Result<Vec<u8>, String> {
    let owned: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    let (code, stdout, stderr) = run_git(git_dir, &owned, input, envs)?;
    if code != 0 {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&stderr).trim()
        ));
    }
    Ok(stdout)
}

fn split_commit_object(raw: &[u8]) -> Result<(String, Vec<u8>), String> {
    let Some(pos) = raw.windows(2).position(|window| window == b"\n\n") else {
        return Err("commit object has no header/message separator".to_string());
    };
    Ok((
        String::from_utf8_lossy(&raw[..pos]).into_owned(),
        raw[pos + 2..].to_vec(),
    ))
}

fn parse_identity(value: &str, role: &str) -> Result<(String, String, String, String), String> {
    let error = || format!("unparseable {role} identity: {}", gov_util::py_repr(value));
    let bytes = value.as_bytes();
    let mut tz_start = value.len();
    while tz_start > 0 && !bytes[tz_start - 1].is_ascii_whitespace() {
        tz_start -= 1;
    }
    if tz_start == 0 {
        return Err(error());
    }
    let tz = &value[tz_start..];
    let tz_ok = tz.len() == 5
        && (tz.as_bytes()[0] == b'+' || tz.as_bytes()[0] == b'-')
        && tz.as_bytes()[1..].iter().all(|b| b.is_ascii_digit());
    if !tz_ok || tz_start < 2 {
        return Err(error());
    }
    let before_tz = value[..tz_start - 1].trim_end_matches([' ', '\t']);
    let ts_start = before_tz
        .rfind(|c: char| c == ' ' || c == '\t')
        .map(|i| i + 1)
        .unwrap_or(0);
    let ts = &before_tz[ts_start..];
    if ts.is_empty() || !ts.bytes().all(|b| b.is_ascii_digit()) {
        return Err(error());
    }
    let before_ts = before_tz[..ts_start].trim_end_matches([' ', '\t']);
    let Some(gt) = before_ts.strip_suffix('>') else {
        return Err(error());
    };
    let Some(lt) = gt.rfind('<') else {
        return Err(error());
    };
    if gt[lt + 1..].contains(['<', '>']) {
        return Err(error());
    }
    if !gt[..lt].ends_with(' ') {
        return Err(error());
    }
    let name = gt[..lt - 1].to_string();
    let email = gt[lt + 1..].to_string();
    Ok((name, email, ts.to_string(), tz.to_string()))
}

pub fn create_filtered_commit(
    git_dir: &str,
    canonical_commit: &str,
    parents: Option<Vec<String>>,
    update_refs: &[String],
) -> Result<String, String> {
    let raw = git_checked(
        Some(git_dir),
        &["cat-file", "commit", canonical_commit],
        None,
        &[],
    )?;
    let (header, message) = split_commit_object(&raw)?;
    let lines = splitlines_py(&header);
    let trees: Vec<String> = lines
        .iter()
        .filter(|line| line.starts_with("tree "))
        .map(|line| line[5..].trim().to_string())
        .collect();
    if trees.len() != 1 {
        return Err(format!("commit {canonical_commit} has no single tree line"));
    }
    let tree = trees[0].clone();
    let canonical_parents: Vec<String> = lines
        .iter()
        .filter(|line| line.starts_with("parent "))
        .map(|line| line[7..].trim().to_string())
        .collect();
    let chosen_parents = parents.unwrap_or(canonical_parents);
    let authors: Vec<String> = lines
        .iter()
        .filter(|line| line.starts_with("author "))
        .map(|line| line[7..].trim().to_string())
        .collect();
    let committers: Vec<String> = lines
        .iter()
        .filter(|line| line.starts_with("committer "))
        .map(|line| line[10..].trim().to_string())
        .collect();
    if authors.len() != 1 || committers.len() != 1 {
        return Err(format!("commit {canonical_commit} lacks author/committer"));
    }
    let (author_name, author_email, author_ts, author_tz) = parse_identity(&authors[0], "author")?;
    let (committer_name, committer_email, committer_ts, committer_tz) =
        parse_identity(&committers[0], "committer")?;
    let filtered = filter_mirror_message_bytes(&message);
    let filtered_text = String::from_utf8_lossy(&filtered).into_owned();
    if !forbidden_trailers(&filtered_text).is_empty() {
        return Err("filtered message still contains a trailer".to_string());
    }
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let message_path = std::env::temp_dir().join(format!(
        "tekmerion-mirror-msg-{}-{counter}",
        std::process::id()
    ));
    fs::write(&message_path, &filtered)
        .map_err(|error| format!("cannot write temporary message: {error}"))?;
    let envs = vec![
        ("GIT_AUTHOR_NAME".to_string(), author_name),
        ("GIT_AUTHOR_EMAIL".to_string(), author_email),
        (
            "GIT_AUTHOR_DATE".to_string(),
            format!("{author_ts} {author_tz}"),
        ),
        ("GIT_COMMITTER_NAME".to_string(), committer_name),
        ("GIT_COMMITTER_EMAIL".to_string(), committer_email),
        (
            "GIT_COMMITTER_DATE".to_string(),
            format!("{committer_ts} {committer_tz}"),
        ),
    ];
    let message_path_str = message_path.to_string_lossy().into_owned();
    let mut args: Vec<String> = vec!["commit-tree".to_string(), tree];
    for parent in &chosen_parents {
        args.push("-p".to_string());
        args.push(parent.clone());
    }
    args.push("-F".to_string());
    args.push(message_path_str);
    let result = run_git(Some(git_dir), &args, None, &envs);
    let _ = fs::remove_file(&message_path);
    let (code, stdout, stderr) = result?;
    if code != 0 {
        return Err(format!(
            "git commit-tree failed: {}",
            String::from_utf8_lossy(&stderr).trim()
        ));
    }
    let mirror_commit = String::from_utf8_lossy(&stdout).trim().to_string();
    let check = git_checked(
        Some(git_dir),
        &["cat-file", "commit", &mirror_commit],
        None,
        &[],
    )?;
    let (_, check_message) = split_commit_object(&check)?;
    if !forbidden_trailers(&String::from_utf8_lossy(&check_message)).is_empty() {
        return Err("created mirror commit has a trailer".to_string());
    }
    for reference in update_refs {
        git_checked(
            Some(git_dir),
            &["update-ref", reference, &mirror_commit],
            None,
            &[],
        )?;
    }
    Ok(mirror_commit)
}

pub fn reachable_commit_messages(
    git_dir: &str,
    refs: &[String],
) -> Result<Vec<(String, String)>, String> {
    let mut args: Vec<String> = vec!["rev-list".to_string()];
    args.extend(refs.iter().cloned());
    let owned_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let listing = git_checked(Some(git_dir), &owned_refs, None, &[])?;
    let hashes: Vec<String> = splitlines_py(&String::from_utf8_lossy(&listing))
        .into_iter()
        .map(|s| s.to_string())
        .collect();
    if hashes.is_empty() {
        return Ok(Vec::new());
    }
    let payload: String = hashes.iter().map(|hash| format!("{hash}\n")).collect();
    let (code, stdout, stderr) = run_git(
        Some(git_dir),
        &["cat-file".to_string(), "--batch".to_string()],
        Some(payload.as_bytes()),
        &[],
    )?;
    if code != 0 {
        return Err(format!(
            "git cat-file --batch failed: {}",
            String::from_utf8_lossy(&stderr).trim()
        ));
    }
    let mut records = Vec::new();
    let mut pos = 0usize;
    let read_line = |data: &[u8], pos: &mut usize| -> Option<Vec<u8>> {
        if *pos >= data.len() {
            return None;
        }
        let start = *pos;
        while *pos < data.len() && data[*pos] != b'\n' {
            *pos += 1;
        }
        let line = data[start..*pos].to_vec();
        if *pos < data.len() {
            *pos += 1;
        }
        Some(line)
    };
    for commit in hashes {
        let Some(header) = read_line(&stdout, &mut pos) else {
            break;
        };
        let parts: Vec<&[u8]> = header
            .split(|b| b.is_ascii_whitespace())
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() < 3 || parts[1] != b"commit" {
            continue;
        }
        let size: usize = match std::str::from_utf8(parts[2])
            .ok()
            .and_then(|s| s.parse().ok())
        {
            Some(size) => size,
            None => continue,
        };
        let end = (pos + size).min(stdout.len());
        let raw = stdout[pos..end].to_vec();
        pos = end;
        if pos < stdout.len() {
            pos += 1;
        }
        let (_, message) = split_commit_object(&raw)?;
        records.push((commit, String::from_utf8_lossy(&message).into_owned()));
    }
    Ok(records)
}

pub fn all_refs(git_dir: &str) -> Result<Vec<String>, String> {
    let raw = git_checked(
        Some(git_dir),
        &[
            "for-each-ref",
            "--format=%(refname)",
            "refs/heads",
            "refs/tags",
        ],
        None,
        &[],
    )?;
    Ok(splitlines_py(&String::from_utf8_lossy(&raw))
        .into_iter()
        .filter(|line| !line.is_empty())
        .map(|line| line.to_string())
        .collect())
}

pub fn check_refs(git_dir: &str, refs: &[String]) -> Result<Vec<(String, usize, String)>, String> {
    let mut failures = Vec::new();
    for (commit, message) in reachable_commit_messages(git_dir, refs)? {
        for (number, line) in forbidden_trailers(&message) {
            failures.push((commit.clone(), number, line));
        }
    }
    Ok(failures)
}

fn read_text_file(path: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn run_cli(args: &[String]) -> i32 {
    match run_cli_inner(args) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("commit_attribution: {error}");
            2
        }
    }
}

fn run_cli_inner(args: &[String]) -> Result<i32, String> {
    let Some(command) = args.first() else {
        return Ok(usage_error());
    };
    match command.as_str() {
        "check" => {
            let mut message_file: Option<String> = None;
            let mut message_text: Option<String> = None;
            let mut i = 1usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--message-file" => {
                        if i + 1 >= args.len() {
                            return Ok(usage_error());
                        }
                        message_file = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--message-text" => {
                        if i + 1 >= args.len() {
                            return Ok(usage_error());
                        }
                        message_text = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "-h" | "--help" => {
                        println!("usage: commit_attribution check (--message-file FILE | --message-text TEXT)");
                        return Ok(0);
                    }
                    _ => return Ok(usage_error()),
                }
            }
            let message = match (message_file, message_text) {
                (Some(file), None) => read_text_file(&file)?,
                (None, Some(text)) => text,
                _ => return Ok(usage_error()),
            };
            let found = check_message(&message);
            if !found.is_empty() {
                for (number, line) in found {
                    eprintln!(
                        "commit_attribution: forbidden co-author trailer at line {number}: {}",
                        line.trim()
                    );
                }
                eprintln!("commit_attribution: remove co-author trailers before committing");
                return Ok(1);
            }
            Ok(0)
        }
        "mirror-commit" => {
            let mut git_dir: Option<String> = None;
            let mut canonical: Option<String> = None;
            let mut parents: Option<Vec<String>> = None;
            let mut update_refs: Vec<String> = Vec::new();
            let mut i = 1usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--git-dir" | "--canonical-commit" | "--parent" | "--update-ref" => {
                        if i + 1 >= args.len() {
                            return Ok(usage_error());
                        }
                        let value = args[i + 1].clone();
                        match args[i].as_str() {
                            "--git-dir" => git_dir = Some(value),
                            "--canonical-commit" => canonical = Some(value),
                            "--parent" => parents.get_or_insert_with(Vec::new).push(value),
                            _ => update_refs.push(value),
                        }
                        i += 2;
                    }
                    "-h" | "--help" => {
                        println!("usage: commit_attribution mirror-commit --git-dir DIR --canonical-commit SHA [--parent REF] [--update-ref REF]");
                        return Ok(0);
                    }
                    _ => return Ok(usage_error()),
                }
            }
            let (Some(git_dir), Some(canonical)) = (git_dir, canonical) else {
                return Ok(usage_error());
            };
            let commit = create_filtered_commit(&git_dir, &canonical, parents, &update_refs)?;
            println!("{commit}");
            Ok(0)
        }
        "check-refs" => {
            let mut git_dir: Option<String> = None;
            let mut refs: Vec<String> = Vec::new();
            let mut all = false;
            let mut i = 1usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--git-dir" | "--ref" => {
                        if i + 1 >= args.len() {
                            return Ok(usage_error());
                        }
                        let value = args[i + 1].clone();
                        if args[i] == "--git-dir" {
                            git_dir = Some(value);
                        } else {
                            refs.push(value);
                        }
                        i += 2;
                    }
                    "--all-refs" => {
                        all = true;
                        i += 1;
                    }
                    "-h" | "--help" => {
                        println!("usage: commit_attribution check-refs --git-dir DIR [--ref REF] [--all-refs]");
                        return Ok(0);
                    }
                    _ => return Ok(usage_error()),
                }
            }
            let Some(git_dir) = git_dir else {
                return Ok(usage_error());
            };
            if all {
                refs.extend(all_refs(&git_dir)?);
            }
            let mut deduped: Vec<String> = Vec::new();
            for reference in refs {
                if !deduped.contains(&reference) {
                    deduped.push(reference);
                }
            }
            if deduped.is_empty() {
                eprintln!("commit_attribution: no refs selected");
                return Ok(2);
            }
            let failures = check_refs(&git_dir, &deduped)?;
            if !failures.is_empty() {
                for (commit, number, line) in failures {
                    eprintln!(
                        "commit_attribution: {commit} line {number}: {}",
                        line.trim()
                    );
                }
                return Ok(1);
            }
            println!("commit_attribution: clean refs={}", deduped.len());
            Ok(0)
        }
        "-h" | "--help" => {
            println!("usage: commit_attribution {{check,mirror-commit,check-refs}} ...");
            Ok(0)
        }
        _ => Ok(usage_error()),
    }
}

fn usage_error() -> i32 {
    eprintln!("commit_attribution: error: invalid arguments (use --help)");
    2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailer_matching_and_filtering_preserve_other_lines() {
        let message = "Subject\n\nBody.\n\nCo-authored-by: A <a@example.com>\n  co-authored-by: B <b@example.com>\nTail\n";
        assert_eq!(forbidden_trailers(message).len(), 2);
        assert_eq!(filter_mirror_message(message), "Subject\n\nBody.\n\nTail\n");
        assert!(forbidden_trailers(
            "Subject\n\nDiscussion of Co-authored-by: in prose is not a trailer.\n"
        )
        .is_empty());
    }

    #[test]
    fn identity_parser_accepts_standard_git_identity() {
        let (name, email, ts, tz) =
            parse_identity("Riaan de Beer <x@y> 1700000000 +0200", "author").unwrap();
        assert_eq!(name, "Riaan de Beer");
        assert_eq!(email, "x@y");
        assert_eq!(ts, "1700000000");
        assert_eq!(tz, "+0200");
        assert!(parse_identity("bad", "author").is_err());
    }
}

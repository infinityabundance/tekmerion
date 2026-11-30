//! Refusal-site mutation harness for the native checker (Ordeal O9.3 remainder).
//!
//! Every `Err(..)` expression in a native module is replaced in turn with
//! `Ok(todo!())`, a well-typed "never refuse" mutant. `todo!()` has type `!`, so
//! the replacement is type-correct for any `Result<_, _>` return; any test that
//! merely *reaches* the site panics and kills the mutant. Sites whose `Ok`
//! payload is not a `Result` do not compile and are reported `INVALID` and
//! excluded, never counted as killed.
//!
//! AST-free and in-place, with a backup restored on drop. **Not on the verdict
//! path.** Exit 0 only when no valid mutant survives.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const NEEDLE: &[u8] = b"Err(";
const MUTANT: &str = "Ok(todo!())";
const BACKUP_SUFFIX: &str = ".rs.orig";

struct Job {
    file: &'static str,
    test: &'static str,
}

/// Native modules and the integration test that exercises them.
fn jobs() -> Vec<Job> {
    vec![
        Job {
            file: "src/native/check.rs",
            test: "native",
        },
        Job {
            file: "src/native/lrat.rs",
            test: "native",
        },
        Job {
            file: "src/native/cert.rs",
            test: "native",
        },
        Job {
            file: "src/native/bitblast.rs",
            test: "native",
        },
    ]
}

struct Restore {
    path: PathBuf,
    original: Vec<u8>,
}

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = fs::write(&self.path, &self.original);
    }
}

fn identifier(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_' || ch == b'\''
}

fn skip_string(src: &[u8], mut i: usize) -> usize {
    let quote = src[i];
    i += 1;
    while i < src.len() {
        if src[i] == b'\\' {
            i += 2;
            continue;
        }
        if src[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    src.len()
}

fn skip_line_comment(src: &[u8], i: usize) -> usize {
    let mut j = i;
    while j < src.len() && src[j] != b'\n' {
        j += 1;
    }
    j
}

/// Spans of `Err(..)` expressions, with the line each starts on.
fn find_sites(src: &[u8]) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < src.len() {
        match src[i] {
            b'"' => {
                i = skip_string(src, i);
                continue;
            }
            b'/' if i + 1 < src.len() && src[i + 1] == b'/' => {
                i = skip_line_comment(src, i);
                continue;
            }
            _ => {}
        }
        if src[i..].starts_with(NEEDLE) && (i == 0 || !identifier(src[i - 1])) {
            let mut depth = 0i32;
            let mut j = i + NEEDLE.len() - 1; // the '('
            while j < src.len() {
                match src[j] {
                    b'"' => {
                        j = skip_string(src, j);
                        continue;
                    }
                    b'/' if j + 1 < src.len() && src[j + 1] == b'/' => {
                        j = skip_line_comment(src, j);
                        continue;
                    }
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            j += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            let line = 1 + src[..i].iter().filter(|&&b| b == b'\n').count();
            out.push((i, j, line));
            i = j;
            continue;
        }
        i += 1;
    }
    out
}

fn run_tests(root: &Path, test: &str) -> (bool, String) {
    let out = Command::new("cargo")
        .args(["test", "--offline", "--test", test, "--quiet"])
        .current_dir(root)
        .output();
    match out {
        Ok(o) => {
            let mut text = String::from_utf8_lossy(&o.stdout).to_string();
            text.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.success(), text)
        }
        Err(e) => (false, format!("cannot run cargo: {e}")),
    }
}

struct Tally {
    sites: usize,
    killed: usize,
    invalid: usize,
    survivors: usize,
}

fn mutate_job(root: &Path, job: &Job) -> Option<Tally> {
    let target = root.join(job.file);
    let backup = PathBuf::from(format!("{}{BACKUP_SUFFIX}", target.display()));
    if backup.exists() {
        eprintln!(
            "REFUSING: stale backup {} from an interrupted run; move it back first",
            backup.display()
        );
        return None;
    }
    let original = fs::read(&target).ok()?;
    let sites = find_sites(&original);
    if sites.is_empty() {
        eprintln!("no Err( sites found in {}", job.file);
        return None;
    }
    fs::write(&backup, &original).ok()?;
    let _restore = Restore {
        path: target.clone(),
        original: original.clone(),
    };

    let mut killed = 0usize;
    let mut invalid = 0usize;
    let mut survivors = 0usize;
    for (start, end, line) in &sites {
        let mut mutant = original.clone();
        mutant.splice(*start..*end, MUTANT.bytes());
        if fs::write(&target, &mutant).is_err() {
            eprintln!("ERROR cannot write {}", target.display());
            return None;
        }
        let (passed, output) = run_tests(root, job.test);
        if passed {
            println!("SURVIVED {} line {line:4}", job.file);
            survivors += 1;
        } else if output.contains("error[") || output.contains("could not compile") {
            println!("INVALID  {} line {line:4}", job.file);
            invalid += 1;
        } else {
            killed += 1;
        }
        let _ = fs::write(&target, &original);
    }
    let _ = fs::remove_file(&backup);
    Some(Tally {
        sites: sites.len(),
        killed,
        invalid,
        survivors,
    })
}

pub fn run(args: &[String]) -> i32 {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let filter = args
        .iter()
        .position(|a| a == "--file")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let mut total_sites = 0usize;
    let mut total_killed = 0usize;
    let mut total_invalid = 0usize;
    let mut total_survivors = 0usize;
    for job in jobs() {
        if let Some(f) = &filter {
            if f != job.file {
                continue;
            }
        }
        println!("== {}", job.file);
        match mutate_job(&root, &job) {
            Some(tally) => {
                let valid = tally.sites - tally.invalid;
                println!(
                    "{}: killed {}/{valid} valid ({} invalid of {})",
                    job.file, tally.killed, tally.invalid, tally.sites
                );
                total_sites += tally.sites;
                total_killed += tally.killed;
                total_invalid += tally.invalid;
                total_survivors += tally.survivors;
            }
            None => return 2,
        }
    }
    let valid = total_sites - total_invalid;
    if valid == 0 {
        println!("native mutation score: no valid mutants");
        return 2;
    }
    let score = total_killed as f64 / valid as f64;
    println!(
        "native mutation score: {total_killed}/{valid} = {score:.3} ({total_invalid} invalid of {total_sites})"
    );
    if total_survivors == 0 {
        0
    } else {
        1
    }
}

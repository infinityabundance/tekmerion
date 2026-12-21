//! Shared helpers for the T11.131.7f native experiment-tooling tests.
//! Test fixtures contain no Python files and no scripts are executed by tests
//! except the fake `objdump`/`llvm-objdump` shell stubs where explicitly used.
#![allow(dead_code)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::experiment_identity::DECLARED_ENV;

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_7f")
}

pub fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-7f-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

pub fn fixture_text(rel: &str) -> String {
    fs::read_to_string(fixtures().join(rel))
        .unwrap_or_else(|error| panic!("fixture {rel}: {error}"))
}

pub fn fixture_bytes(rel: &str) -> Vec<u8> {
    fs::read(fixtures().join(rel)).unwrap_or_else(|error| panic!("fixture {rel}: {error}"))
}

pub fn bin(name: &str) -> &'static str {
    match name {
        "experiment_xcii464_generate_variants" => {
            env!("CARGO_BIN_EXE_experiment_xcii464_generate_variants")
        }
        "experiment_xcii533_append_receipt" => {
            env!("CARGO_BIN_EXE_experiment_xcii533_append_receipt")
        }
        "experiment_xcii533_append_receipt_s9" => {
            env!("CARGO_BIN_EXE_experiment_xcii533_append_receipt_s9")
        }
        "experiment_xcii533_finalize_sweep" => {
            env!("CARGO_BIN_EXE_experiment_xcii533_finalize_sweep")
        }
        "experiment_xcii533_freeze_run" => {
            env!("CARGO_BIN_EXE_experiment_xcii533_freeze_run")
        }
        "experiment_xcii533_residuals" => env!("CARGO_BIN_EXE_experiment_xcii533_residuals"),
        "experiment_xcii533_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii533_run_sweep"),
        "experiment_xcii533_verify_rerun" => {
            env!("CARGO_BIN_EXE_experiment_xcii533_verify_rerun")
        }
        "experiment_xcii533_write_receipt" => {
            env!("CARGO_BIN_EXE_experiment_xcii533_write_receipt")
        }
        "experiment_xcii534_finalize_manifest" => {
            env!("CARGO_BIN_EXE_experiment_xcii534_finalize_manifest")
        }
        "experiment_xcii534_freeze_run" => {
            env!("CARGO_BIN_EXE_experiment_xcii534_freeze_run")
        }
        "experiment_xcii534_run_generation" => {
            env!("CARGO_BIN_EXE_experiment_xcii534_run_generation")
        }
        "experiment_xcii534_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii534_run_sweep"),
        "experiment_xcii548_freeze_run" => {
            env!("CARGO_BIN_EXE_experiment_xcii548_freeze_run")
        }
        "experiment_xcii548_run_generation" => {
            env!("CARGO_BIN_EXE_experiment_xcii548_run_generation")
        }
        "experiment_xcii548_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii548_run_sweep"),
        "experiment_xcii548_validate_manifest" => {
            env!("CARGO_BIN_EXE_experiment_xcii548_validate_manifest")
        }
        "experiment_xcii555_evidence_verify_perm" => {
            env!("CARGO_BIN_EXE_experiment_xcii555_evidence_verify_perm")
        }
        "experiment_xcii555_freeze_run" => {
            env!("CARGO_BIN_EXE_experiment_xcii555_freeze_run")
        }
        "experiment_xcii555_make_permuted" => {
            env!("CARGO_BIN_EXE_experiment_xcii555_make_permuted")
        }
        "experiment_xcii557_pool" => env!("CARGO_BIN_EXE_experiment_xcii557_pool"),
        other => panic!("unknown binary {other}"),
    }
}

fn clean_env(command: &mut Command) {
    for name in DECLARED_ENV {
        command.env_remove(name);
    }
    for name in [
        "TEKMERION_REPO_ROOT",
        "TEKMERION_SEED_REGISTER",
        "TEKMERION_SEED_REORDER",
        "TEKMERION_SEED_SUBSTITUTION",
        "TEKMERION_OUT_ROOT",
        "TEKMERION_MANIFEST",
        "TEKMERION_TAG",
        "TEKMERION_EXPERIMENT",
    ] {
        command.env_remove(name);
    }
}

pub fn run_bin(name: &str, args: &[&str], cwd: &Path, envs: &[(&str, &str)]) -> Output {
    run_bin_with_path(name, args, cwd, envs, None)
}

pub fn run_bin_with_path(
    name: &str,
    args: &[&str],
    cwd: &Path,
    envs: &[(&str, &str)],
    path_prepend: Option<&Path>,
) -> Output {
    let mut command = Command::new(bin(name));
    command.args(args).current_dir(cwd);
    clean_env(&mut command);
    for (key, value) in envs {
        command.env(key, value);
    }
    if let Some(prefix) = path_prepend {
        let existing = std::env::var("PATH").unwrap_or_default();
        let joined = format!("{}:{existing}", prefix.display());
        command.env("PATH", joined);
    }
    command
        .output()
        .unwrap_or_else(|error| panic!("running {name}: {error}"))
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn rc(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

pub fn normalize_root(text: &str, root: &Path) -> String {
    let raw = root.to_string_lossy();
    text.replace(&raw as &str, "<ROOT>")
}

pub fn normalize_deadline(text: &str) -> String {
    let marker = "deadline in ";
    let mut out = String::new();
    let mut rest = text;
    while let Some(pos) = rest.find(marker) {
        out.push_str(&rest[..pos + marker.len()]);
        let after = &rest[pos + marker.len()..];
        let mut end = 0usize;
        let chars: Vec<char> = after.chars().collect();
        if !chars.is_empty() && chars[0] == '-' {
            end = 1;
        }
        while end < chars.len() && chars[end].is_ascii_digit() {
            end += 1;
        }
        if end < chars.len() && chars[end] == 's' {
            out.push_str("<T>s");
            let consumed: usize = chars[..=end].iter().map(|c| c.len_utf8()).sum();
            rest = &after[consumed..];
        } else {
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

pub fn copy_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
}

/// Materialize the committed freeze/sweep template repository in `dest`,
/// stripping `.fixture` names, mapping the bench/bin helper paths into their
/// runtime locations, and creating the deterministic git commit recorded in
/// the Python fixtures.
pub fn materialize_freeze_repo(dest: &Path) {
    let template = fixtures().join("freeze_repo");
    fn walk(src: &Path, rel: &str, dest: &Path) {
        for entry in fs::read_dir(src).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel_child = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if path.is_dir() {
                walk(&path, &rel_child, dest);
                continue;
            }
            let dest_rel = if rel_child == "bin/emit_x86.fixture" || rel_child == "bin/emit_x86" {
                "target/debug/emit_x86".to_string()
            } else if rel_child == "bin/emit_release.fixture" || rel_child == "bin/emit_release" {
                "target/release/emit".to_string()
            } else if let Some(rest) = rel_child.strip_prefix("bench/") {
                let cleaned = rest.strip_suffix(".fixture").unwrap_or(rest);
                format!(".bench/{cleaned}")
            } else {
                rel_child
                    .strip_suffix(".fixture")
                    .unwrap_or(&rel_child)
                    .to_string()
            };
            let out = dest.join(&dest_rel);
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::copy(&path, &out).unwrap();
            if dest_rel == "target/debug/emit_x86" || dest_rel == "target/release/emit" {
                fs::set_permissions(&out, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
    }
    walk(&template, "", dest);
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args(args)
            .current_dir(dest)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&["config", "user.email", "t@example.test"]);
    git(&["config", "user.name", "t"]);
    git(&[
        "add",
        "src",
        "research/experiments/xcii464/generate_variants.py",
    ]);
    let output = Command::new("git")
        .args([
            "-c",
            "user.email=t@example.test",
            "-c",
            "user.name=t",
            "commit",
            "--no-verify",
            "-q",
            "-m",
            "init",
        ])
        .env("GIT_AUTHOR_DATE", "2000-01-01T00:00:00 +0000")
        .env("GIT_COMMITTER_DATE", "2000-01-01T00:00:00 +0000")
        .current_dir(dest)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git commit failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

pub fn copy_fixture_file(src_rel: &str, dest: &Path) {
    let dst = dest;
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::copy(fixtures().join(src_rel), dst).unwrap();
}

/// Write one of the committed receipt/bench fixture files.
pub fn write_receipt_bench(root: &Path, bench_rel: &str) {
    let bench = root.join(bench_rel);
    fs::create_dir_all(&bench).unwrap();
    let sources = fixtures().join("receipts/bench");
    for entry in fs::read_dir(sources).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), bench.join(entry.file_name())).unwrap();
    }
}

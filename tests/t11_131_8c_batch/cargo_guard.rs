//! Ported `tests/test_cargo_guard.py` (T11.131.8c).
//!
//! Exercises the committed shell wrappers with a shell-only fake helper that
//! records argv as JSON (the Python prototype's fake helper used python3).
//! No real cargo invocation and no Python runtime.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use crate::support::*;

fn direct_script() -> std::path::PathBuf {
    repo_root().join("tools/cap_cargo_direct.sh")
}

fn guard_script() -> std::path::PathBuf {
    repo_root().join("tools/cargo_guard.sh")
}

fn write_executable(path: &std::path::Path, text: &str) {
    fs::write(path, text).unwrap();
    let mut perms = fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).unwrap();
}

fn make_fake(tmp: &std::path::Path, body: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let record = tmp.join("argv.json");
    let fake = tmp.join("fake_cap_cargo.sh");
    let template = r#"#!/usr/bin/env bash
set -u
if [ "$(type -t cargo 2>/dev/null || true)" = "function" ]; then
  echo "leaked cargo function" >&2
  exit 99
fi
{
  printf '{"argv":['
  first=1
  for a in "$@"; do
    if [ "$first" -eq 1 ]; then first=0; else printf ','; fi
    esc=$(printf '%s' "$a" | sed 's/\\/\\\\/g; s/"/\\"/g')
    printf '"%s"' "$esc"
  done
  printf ']}\n'
} > @RECORD@
"#;
    let script = template.replace("@RECORD@", record.to_string_lossy().as_ref()) + body;
    write_executable(&fake, &script);
    (fake, record)
}

fn clean_command(
    program: &str,
    args: &[&str],
    cwd: &std::path::Path,
    env_extra: &[(&str, &str)],
) -> Run {
    let mut command = Command::new(program);
    command.args(args).current_dir(cwd);
    for (key, _) in std::env::vars() {
        if key.starts_with("TEKMERION_CARGO_") || key.starts_with("TEKMERION_CAP_CARGO_") {
            command.env_remove(key);
        }
    }
    for (key, value) in env_extra {
        command.env(key, value);
    }
    output_to_run(
        command
            .output()
            .unwrap_or_else(|error| panic!("running {program}: {error}")),
    )
}

fn run_direct(env_extra: &[(&str, &str)], args: &[&str]) -> Run {
    let direct = direct_script().to_string_lossy().into_owned();
    let mut argv = vec!["--direct"];
    argv.extend_from_slice(args);
    let mut full = vec![direct.as_str()];
    full.extend_from_slice(args);
    let run = clean_command(&direct, args, &repo_root(), env_extra);
    let _ = argv;
    let _ = full;
    run
}

fn recorded_argv(record: &std::path::Path) -> Vec<String> {
    let text =
        fs::read_to_string(record).unwrap_or_else(|e| panic!("read {}: {e}", record.display()));
    let document = parse_j(&text);
    j_str_array(&document, &["argv"])
}

#[test]
fn test_translates_plain_cargo_arguments() {
    let tmp = TempDir::new("cg-translate");
    let (fake, record) = make_fake(tmp.path(), "");
    let mut owned = vec![
        fake.to_string_lossy().into_owned(),
        String::from("placeholder"),
    ];
    let _ = &mut owned;
    let env_value = format!("{}", fake.display());
    let completed = run_direct(
        &[("TEKMERION_CAP_CARGO_HELPER", env_value.as_str())],
        &["test", "--offline", "--test", "name with spaces"],
    );
    assert_eq!(completed.code, 0, "{}", completed.stderr);
    assert_eq!(
        recorded_argv(&record),
        vec![
            "--timeout",
            "1200",
            "16G",
            "--",
            "cargo",
            "test",
            "--offline",
            "--test",
            "name with spaces",
        ]
    );
}

#[test]
fn test_env_overrides_timeout_and_cap() {
    let tmp = TempDir::new("cg-env");
    let (fake, record) = make_fake(tmp.path(), "");
    let fake_text = fake.to_string_lossy().into_owned();
    let completed = run_direct(
        &[
            ("TEKMERION_CAP_CARGO_HELPER", fake_text.as_str()),
            ("TEKMERION_CARGO_TIMEOUT", "300"),
            ("TEKMERION_CARGO_CAP", "12G"),
        ],
        &["build", "--release"],
    );
    assert_eq!(completed.code, 0, "{}", completed.stderr);
    assert_eq!(
        recorded_argv(&record),
        vec![
            "--timeout",
            "300",
            "12G",
            "--",
            "cargo",
            "build",
            "--release",
        ]
    );
}

#[test]
fn test_invalid_inputs_refuse_without_launch() {
    let tmp = TempDir::new("cg-invalid");
    let (fake, record) = make_fake(tmp.path(), "");
    let fake_text = fake.to_string_lossy().into_owned();
    let missing = tmp.path().join("missing").to_string_lossy().into_owned();
    let cases: [(&str, &str, &str); 4] = [
        ("TEKMERION_CARGO_TIMEOUT", "abc", "integer seconds"),
        ("TEKMERION_CARGO_TIMEOUT", "0", "must be positive"),
        ("TEKMERION_CARGO_CAP", "lots", "bad TEKMERION_CARGO_CAP"),
        (
            "TEKMERION_CAP_CARGO_HELPER",
            missing.as_str(),
            "missing executable",
        ),
    ];
    for (key, value, needle) in cases {
        let env_value = if key == "TEKMERION_CAP_CARGO_HELPER" {
            value.to_string()
        } else {
            fake_text.clone()
        };
        let mut envs: Vec<(&str, &str)> = Vec::new();
        if key == "TEKMERION_CAP_CARGO_HELPER" {
            envs.push(("TEKMERION_CAP_CARGO_HELPER", env_value.as_str()));
        } else {
            envs.push(("TEKMERION_CAP_CARGO_HELPER", fake_text.as_str()));
            envs.push((key, value));
        }
        let completed = run_direct(&envs, &["test"]);
        assert_eq!(completed.code, 2, "{key}={value}: {}", completed.stderr);
        assert!(completed.stderr.contains(needle), "{}", completed.stderr);
        assert!(!record.exists(), "helper ran for {key}={value}");
    }
}

#[test]
fn test_exit_status_is_propagated() {
    let tmp = TempDir::new("cg-exit");
    let (fake, _record) = make_fake(tmp.path(), "exit 7\n");
    let fake_text = fake.to_string_lossy().into_owned();
    let completed = run_direct(
        &[("TEKMERION_CAP_CARGO_HELPER", fake_text.as_str())],
        &["test"],
    );
    assert_eq!(completed.code, 7, "{}", completed.stderr);
}

#[test]
fn test_no_recursion_with_exported_cargo_function() {
    let tmp = TempDir::new("cg-recursion");
    let (fake, record) = make_fake(tmp.path(), "");
    let marker = tmp.path().join("recursive_cargo_called");
    let direct = direct_script().to_string_lossy().into_owned();
    let script = format!(
        "cargo() {{ touch {}; }}\nexport -f cargo\nexec {} test --offline\n",
        marker.display(),
        direct
    );
    let fake_text = fake.to_string_lossy().into_owned();
    let completed = clean_command(
        "bash",
        &["-c", &script],
        &repo_root(),
        &[("TEKMERION_CAP_CARGO_HELPER", fake_text.as_str())],
    );
    assert_eq!(completed.code, 0, "{}", completed.stderr);
    assert!(!marker.exists(), "exported cargo function was invoked");
    assert_eq!(
        recorded_argv(&record),
        vec![
            "--timeout",
            "1200",
            "16G",
            "--",
            "cargo",
            "test",
            "--offline"
        ]
    );
}

#[test]
fn test_guard_defines_cargo_function_delegating_to_direct_wrapper() {
    let tmp = TempDir::new("cg-guard");
    let (fake, record) = make_fake(tmp.path(), "");
    let guard = guard_script().to_string_lossy().into_owned();
    let script = format!(". {guard}\ntype -t cargo\ncargo test --offline\n");
    let fake_text = fake.to_string_lossy().into_owned();
    let completed = clean_command(
        "bash",
        &["-c", &script],
        &repo_root(),
        &[("TEKMERION_CAP_CARGO_HELPER", fake_text.as_str())],
    );
    assert_eq!(completed.code, 0, "{}", completed.stderr);
    assert_eq!(completed.stdout.lines().next().unwrap_or(""), "function");
    assert_eq!(
        recorded_argv(&record),
        vec![
            "--timeout",
            "1200",
            "16G",
            "--",
            "cargo",
            "test",
            "--offline"
        ]
    );
}

#[test]
fn test_project_zed_settings_exclude_large_trees_and_rust_analyzer_dirs() {
    let data = parse_j_file(&repo_root().join(".zed/settings.json"));
    let exclusions = j_arr(&data, &["file_scan_exclusions"])
        .iter()
        .map(|item| item.as_str().unwrap_or("").to_string())
        .collect::<Vec<_>>();
    for needle in [
        "**/.bench",
        "**/target",
        "**/.git",
        "**/research/sealed/artifacts",
        "**/research/evidence",
        "**/research/axis-a/observations",
        "**/__pycache__",
        "**/.pytest_cache",
    ] {
        assert!(exclusions.contains(&needle.to_string()), "missing {needle}");
    }
    assert!(exclusions.contains(&"...".to_string()));
    let ra = j_arr(
        &data,
        &[
            "lsp",
            "rust-analyzer",
            "initialization_options",
            "files",
            "exclude",
        ],
    )
    .iter()
    .map(|item| item.as_str().unwrap_or("").to_string())
    .collect::<Vec<_>>();
    for needle in [
        ".bench",
        "target",
        "research/sealed/artifacts",
        "research/evidence",
        "research/axis-a/observations",
    ] {
        assert!(ra.contains(&needle.to_string()), "missing {needle}");
    }
}

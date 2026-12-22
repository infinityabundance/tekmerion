//! T11.131.7e integration tests: native Rust ports of the arithmetic-boundary,
//! proof-access and remaining development prototypes.
//!
//! Fixtures under `tests/fixtures/t11_131_7e/` were recorded from the Python
//! prototypes before the port; these tests invoke only native Rust binaries or
//! library APIs and require no Python runtime. Write-mode tests operate on
//! temporary copies; no protected path, proof/kernel/HOL build, network or
//! real answer text is written or emitted by a test.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::dev_assurance_lifecycle_lifecycle as lc;
use tekmerion::tools::dev_e2e_demo_demo;
use tekmerion::tools::py_json::{self, ParseOptions, J};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_7e")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-7e-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn bin_path(name: &str) -> &'static str {
    match name {
        "arith_boundary" => env!("CARGO_BIN_EXE_arith_boundary"),
        "proof_access" => env!("CARGO_BIN_EXE_proof_access"),
        "dev_invariant_placement_demo" => env!("CARGO_BIN_EXE_dev_invariant_placement_demo"),
        "dev_dsfb_discovery_demo" => env!("CARGO_BIN_EXE_dev_dsfb_discovery_demo"),
        "dev_assurance_lifecycle_demo" => env!("CARGO_BIN_EXE_dev_assurance_lifecycle_demo"),
        "todo_tracker" => env!("CARGO_BIN_EXE_todo_tracker"),
        "research_scheduler" => env!("CARGO_BIN_EXE_research_scheduler"),
        "dev_agent_workflow_demo" => env!("CARGO_BIN_EXE_dev_agent_workflow_demo"),
        "dev_e2e_demo" => env!("CARGO_BIN_EXE_dev_e2e_demo"),
        other => panic!("unknown binary {other}"),
    }
}

fn run_bin_with(name: &str, args: &[&str], cwd: &Path, env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(bin_path(name));
    command.args(args).current_dir(cwd);
    command.env_remove("TEKMERION_REPO_ROOT");
    for (key, value) in env {
        command.env(key, value);
    }
    command
        .output()
        .unwrap_or_else(|error| panic!("running {name}: {error}"))
}

fn run_bin(name: &str, args: &[&str], cwd: &Path) -> Output {
    run_bin_with(name, args, cwd, &[])
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn fixture_text(rel: &str) -> String {
    let path = fixtures().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("fixture {}: {error}", path.display()))
}

fn fixture_rc(rel: &str) -> i32 {
    fixture_text(rel)
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("bad rc fixture {rel}"))
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            copy_dir(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
}

fn set_tree_modes(root: &Path, dir_mode: u32, file_mode: u32) {
    fn visit(path: &Path, dir_mode: u32, file_mode: u32) {
        let meta = fs::symlink_metadata(path).unwrap();
        if meta.is_dir() {
            fs::set_permissions(path, fs::Permissions::from_mode(dir_mode)).unwrap();
            for entry in fs::read_dir(path).unwrap() {
                visit(&entry.unwrap().path(), dir_mode, file_mode);
            }
        } else {
            fs::set_permissions(path, fs::Permissions::from_mode(file_mode)).unwrap();
        }
    }
    visit(root, dir_mode, file_mode);
}

fn ensure_private_cleanup(root: &Path) {
    fn visit(path: &Path) {
        if let Ok(meta) = fs::symlink_metadata(path) {
            if meta.is_dir() {
                let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
                if let Ok(entries) = fs::read_dir(path) {
                    for entry in entries.flatten() {
                        visit(&entry.path());
                    }
                }
            } else {
                let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o644));
            }
        }
    }
    visit(root);
    let _ = fs::remove_dir_all(root);
}

fn parse_j(text: &str) -> J {
    py_json::parse(text.trim(), ParseOptions::relaxed())
        .unwrap_or_else(|error| panic!("JSON parse failed: {error:?}\n{text}"))
}

fn normalize_timestamp_line(line: &str) -> String {
    let mut value = parse_j(line);
    value.insert("timestamp_utc", J::str("<TIMESTAMP>"));
    format!("{}\n", value.dumps_canonical(true))
}

/// Replace volatile `"at": "..."` history timestamps in JSON stdout/stderr
/// with a stable placeholder (the Python prototype reads the wall clock when
/// recording history rows; all other bytes are compared exactly).
fn normalize_at_timestamps(text: &str) -> String {
    let needle = "\"at\": \"";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find(needle) {
        out.push_str(&rest[..index + needle.len()]);
        let after = &rest[index + needle.len()..];
        let Some(end) = after.find('"') else {
            out.push_str(after);
            return out;
        };
        out.push_str("<TIMESTAMP>");
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn assert_text_eq(label: &str, actual: &str, expected: &str) {
    if actual != expected {
        let mut diff = Vec::new();
        for (index, (a, b)) in actual.lines().zip(expected.lines()).enumerate() {
            if a != b {
                diff.push(format!("line {}: actual={a:?} expected={b:?}", index + 1));
                if diff.len() >= 8 {
                    break;
                }
            }
        }
        panic!(
            "{label} mismatch\nactual_len={} expected_len={}\n{}\n--- actual ---\n{}\n--- expected ---\n{}",
            actual.len(),
            expected.len(),
            diff.join("\n"),
            actual,
            expected
        );
    }
}

#[test]
fn arith_boundary_parity_and_refusals() {
    let tmp = temp_dir("arith");
    // clean ok tree
    let ok = tmp.join("ok");
    copy_dir(&fixtures().join("arith_boundary/ok"), &ok);

    let out = run_bin("arith_boundary", &["--root", ".", "--json"], &ok);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("arith_boundary/expected/ok.json.rc"))
    );
    assert_text_eq(
        "ok json",
        &stdout(&out),
        &fixture_text("arith_boundary/expected/ok.json"),
    );
    assert_eq!(stderr(&out), "");

    let out = run_bin("arith_boundary", &["--root", ".", "--check"], &ok);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("arith_boundary/expected/ok.summary.rc"))
    );
    assert_text_eq(
        "ok summary",
        &stdout(&out),
        &fixture_text("arith_boundary/expected/ok.summary"),
    );
    assert_eq!(stderr(&out), "");

    // --write-baseline reproduces the recorded baseline file deterministically.
    let baseline_path = ok.join("tools/arith_boundary_baseline.json");
    fs::remove_file(&baseline_path).unwrap();
    let out = run_bin(
        "arith_boundary",
        &[
            "--root",
            ".",
            "--write-baseline",
            "--commit",
            "synthetic-base",
        ],
        &ok,
    );
    assert_eq!(out.status.code(), Some(0));
    assert!(stdout(&out).contains("arith_boundary: wrote"));
    assert_eq!(stderr(&out), "");
    assert_eq!(
        fs::read_to_string(&baseline_path).unwrap(),
        fixture_text("arith_boundary/ok/tools/arith_boundary_baseline.json")
    );

    // missing baseline: evaluated deterministically, --check fails closed.
    let no_base = tmp.join("nobase");
    copy_dir(&fixtures().join("arith_boundary/ok"), &no_base);
    fs::remove_file(no_base.join("tools/arith_boundary_baseline.json")).unwrap();
    let out = run_bin("arith_boundary", &["--root", ".", "--json"], &no_base);
    assert_eq!(out.status.code(), Some(0));
    assert_text_eq(
        "no-baseline json",
        &stdout(&out),
        &fixture_text("arith_boundary/expected/no_baseline.json"),
    );
    let out = run_bin(
        "arith_boundary",
        &["--root", ".", "--json", "--check"],
        &no_base,
    );
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("arith_boundary/expected/no_baseline_check.rc"))
    );
    assert_text_eq(
        "no-baseline check json",
        &stdout(&out),
        &fixture_text("arith_boundary/expected/no_baseline_check.json"),
    );
    let out = run_bin("arith_boundary", &["--root", "."], &no_base);
    assert_text_eq(
        "no-baseline summary",
        &stdout(&out),
        &fixture_text("arith_boundary/expected/no_baseline.summary"),
    );
    let out = run_bin("arith_boundary", &["--root", ".", "--check"], &no_base);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("arith_boundary/expected/no_baseline.summary.rc"))
    );

    // refusal tree: opaque block growth, macro_rules growth and unregistered module.
    let refuse = tmp.join("refuse");
    copy_dir(&fixtures().join("arith_boundary/refuse"), &refuse);
    let out = run_bin("arith_boundary", &["--root", ".", "--json"], &refuse);
    assert_eq!(out.status.code(), Some(0));
    assert_text_eq(
        "refuse json",
        &stdout(&out),
        &fixture_text("arith_boundary/expected/refuse.json"),
    );
    let out = run_bin("arith_boundary", &["--root", "."], &refuse);
    assert_text_eq(
        "refuse summary",
        &stdout(&out),
        &fixture_text("arith_boundary/expected/refuse.summary"),
    );
    let out = run_bin("arith_boundary", &["--root", ".", "--check"], &refuse);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("arith_boundary/expected/refuse.summary.rc"))
    );
    assert_eq!(stderr(&out), "");

    // argument failure is reported with argparse-style exit code 2.
    let out = run_bin("arith_boundary", &["--root"], &ok);
    assert_eq!(out.status.code(), Some(2));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn proof_access_parity_refusals_and_exposure_log() {
    let tmp = temp_dir("proof-access");
    let tree = tmp.join("repo");
    copy_dir(&fixtures().join("proof_access/repo"), &tree);
    fs::create_dir_all(tree.join("research/axis-a")).unwrap();
    set_tree_modes(&tree, 0o755, 0o644);
    let root_text = fs::canonicalize(&tree)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let normalized = |text: &str| text.replace(&root_text, "<REPO>");

    // lock
    let out = run_bin("proof_access", &["--repo", ".", "lock"], &tree);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("proof_access/expected/lock.rc"))
    );
    assert_text_eq(
        "lock",
        &stdout(&out),
        &fixture_text("proof_access/expected/lock.stdout"),
    );
    assert_eq!(stderr(&out), "");

    // status after lock
    let out = run_bin("proof_access", &["--repo", ".", "status"], &tree);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("proof_access/expected/status_locked.rc"))
    );
    assert_text_eq(
        "status locked",
        &normalized(&stdout(&out)),
        &fixture_text("proof_access/expected/status_locked.json"),
    );
    assert_eq!(stderr(&out), "");

    // state file contents
    let state = fs::read_to_string(tree.join(".bench/proof-access-state.json")).unwrap();
    assert_text_eq(
        "state file",
        &normalized(&state),
        &fixture_text("proof_access/expected/state.json"),
    );

    // relock is idempotent
    let out = run_bin("proof_access", &["--repo", ".", "relock"], &tree);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("proof_access/expected/relock.rc"))
    );
    assert_text_eq(
        "relock",
        &stdout(&out),
        &fixture_text("proof_access/expected/relock.stdout"),
    );

    // unlock refusals: reason and operator are both required.
    let out = run_bin("proof_access", &["--repo", ".", "unlock"], &tree);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("proof_access/expected/unlock_missing_reason.rc"))
    );
    assert_text_eq(
        "unlock missing reason",
        &stderr(&out),
        &fixture_text("proof_access/expected/unlock_missing_reason.stderr"),
    );
    let out = run_bin(
        "proof_access",
        &["--repo", ".", "unlock", "--reason", "synthetic reason"],
        &tree,
    );
    assert_eq!(
        out.status.code(),
        Some(fixture_rc(
            "proof_access/expected/unlock_missing_operator.rc"
        ))
    );
    assert_text_eq(
        "unlock missing operator",
        &stderr(&out),
        &fixture_text("proof_access/expected/unlock_missing_operator.stderr"),
    );

    // persistent unlock records the exposure row and restores permissions.
    let out = run_bin(
        "proof_access",
        &[
            "--repo",
            ".",
            "unlock",
            "--reason",
            "synthetic reason",
            "--operator",
            "synthetic operator",
        ],
        &tree,
    );
    assert_eq!(out.status.code(), Some(0));
    assert_text_eq(
        "unlock",
        &stdout(&out),
        &fixture_text("proof_access/expected/unlock.stdout"),
    );
    assert_eq!(stderr(&out), "");
    let log_text =
        fs::read_to_string(tree.join("research/axis-a/proof-consultations.jsonl")).unwrap();
    assert_eq!(
        normalize_timestamp_line(&normalized(log_text.trim_end())),
        normalize_timestamp_line(
            fixture_text("proof_access/expected/unlock_exposure.jsonl").trim_end()
        )
    );
    let mode = fs::metadata(tree.join(".bench/s2n-bignum/x86/proofs/a.ml"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o644);

    let out = run_bin("proof_access", &["--repo", ".", "status"], &tree);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("proof_access/expected/status_unlocked.rc"))
    );
    assert_text_eq(
        "status unlocked",
        &normalized(&stdout(&out)),
        &fixture_text("proof_access/expected/status_unlocked.json"),
    );

    // lock again, then unlock-run restores the lock even on a successful command.
    let out = run_bin("proof_access", &["--repo", ".", "lock"], &tree);
    assert_eq!(out.status.code(), Some(0));
    let out = run_bin(
        "proof_access",
        &[
            "--repo",
            ".",
            "unlock-run",
            "--reason",
            "synthetic run",
            "--operator",
            "synthetic operator",
            "--",
            "/bin/true",
        ],
        &tree,
    );
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("proof_access/expected/unlock_run.rc"))
    );
    assert_eq!(stdout(&out), "");
    assert_eq!(stderr(&out), "");
    let lines: Vec<String> =
        fs::read_to_string(tree.join("research/axis-a/proof-consultations.jsonl"))
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect();
    let last = lines.last().unwrap();
    assert_eq!(
        normalize_timestamp_line(&normalized(last)),
        normalize_timestamp_line(
            fixture_text("proof_access/expected/unlock_run_exposure.jsonl").trim_end()
        )
    );
    let out = run_bin("proof_access", &["--repo", ".", "status"], &tree);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc(
            "proof_access/expected/status_after_unlock_run.rc"
        ))
    );
    assert_text_eq(
        "status after unlock-run",
        &normalized(&stdout(&out)),
        &fixture_text("proof_access/expected/status_after_unlock_run.json"),
    );
    let root_mode = fs::metadata(tree.join(".bench/s2n-bignum/x86/proofs"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(root_mode, 0o000);

    ensure_private_cleanup(&tmp);
}

#[test]
fn deterministic_demo_parity() {
    let repo = repo_root();
    for (binary, fixture, rc_fixture) in [
        (
            "dev_invariant_placement_demo",
            "invariant_placement/demo.stdout",
            "invariant_placement/demo.stdout.rc",
        ),
        (
            "dev_dsfb_discovery_demo",
            "dsfb_discovery/demo.stdout",
            "dsfb_discovery/demo.stdout.rc",
        ),
        (
            "dev_assurance_lifecycle_demo",
            "assurance_lifecycle/demo.stdout",
            "assurance_lifecycle/demo.stdout.rc",
        ),
    ] {
        let out = run_bin(binary, &[], &repo);
        assert_eq!(out.status.code(), Some(fixture_rc(rc_fixture)));
        assert_text_eq(
            &format!("{binary} stdout"),
            &stdout(&out),
            &fixture_text(fixture),
        );
        assert_eq!(stderr(&out), "", "{binary} stderr");
        let again = run_bin(binary, &[], &repo);
        assert_eq!(stdout(&out), stdout(&again), "{binary} deterministic");
    }
}

#[test]
fn todo_tracker_parity_and_errors() {
    let tmp = temp_dir("todo");
    let tree = tmp.join("repo");
    copy_dir(&fixtures().join("todo_tracker/repo"), &tree);
    let root_text = fs::canonicalize(&tree)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let normalized = |text: &str| text.replace(&root_text, "<REPO>");
    let common = [
        "--repo",
        ".",
        "--todo",
        "TODO.md",
        "--db",
        "state.sqlite3",
        "--out-dir",
        "out",
    ];

    let run_case = |label: &str, extra: &[&str]| {
        let mut args: Vec<&str> = extra.to_vec();
        args.extend_from_slice(&common);
        let out = run_bin("todo_tracker", &args, &tree);
        let expected_rc = fixture_rc(&format!("todo_tracker/expected/{label}.rc"));
        assert_eq!(out.status.code(), Some(expected_rc), "{label} rc");
        assert_text_eq(
            &format!("{label} stdout"),
            &normalize_at_timestamps(&normalized(&stdout(&out))),
            &fixture_text(&format!("todo_tracker/expected/{label}.stdout")),
        );
        assert_text_eq(
            &format!("{label} stderr"),
            &normalize_at_timestamps(&normalized(&stderr(&out))),
            &fixture_text(&format!("todo_tracker/expected/{label}.stderr")),
        );
    };

    run_case("scan_json", &["scan", "--json"]);
    for name in [
        "continuation.json",
        "duplicates-review.md",
        "inventory.json",
        "ledger.json",
        "prose-review.md",
        "report.md",
    ] {
        assert_text_eq(
            &format!("exported {name}"),
            &fs::read_to_string(tree.join("out").join(name)).unwrap(),
            &fixture_text(&format!("todo_tracker/expected/out/{name}")),
        );
    }
    run_case("lint_json", &["lint", "--json"]);
    run_case("status_json", &["status", "--json"]);
    run_case("next_json", &["next", "--json"]);
    for sub in [
        "remaining",
        "completed",
        "blocked",
        "unverified",
        "regressions",
    ] {
        let label = format!("{sub}_json");
        run_case(&label, &[sub, "--json"]);
    }
    run_case("inspect_T1_1_json", &["inspect", "T1.1", "--json"]);
    run_case("inspect_missing", &["inspect", "NOPE", "--json"]);
    run_case(
        "audit1_json",
        &[
            "audit",
            "T1.1",
            "--status",
            "in_progress",
            "--note",
            "started",
            "--json",
        ],
    );
    run_case(
        "audit2_open_attempt_json",
        &[
            "audit",
            "T1.1",
            "--status",
            "in_progress",
            "--note",
            "progress",
            "--action",
            "implement fixture",
            "--result",
            "partial",
            "--tests",
            "unit",
            "--remaining",
            "finish",
            "--next-action",
            "continue",
            "--open-attempt",
            "--json",
        ],
    );
    run_case("report_json", &["report", "--json"]);
    run_case("report_write_json", &["report", "--write", "--json"]);
    assert_text_eq(
        "report after --write",
        &fs::read_to_string(tree.join("out/report.md")).unwrap(),
        &fixture_text("todo_tracker/expected/out/report_after_write.md"),
    );
    run_case("resume_json", &["resume", "--json"]);
    run_case(
        "restore_json",
        &[
            "restore",
            "--from",
            "out/inventory.json",
            "--force",
            "--json",
        ],
    );
    run_case("next_defer_missing_reason", &["next", "--defer", "T1.1"]);

    // human scan output matches Python's recorded summary.
    let mut args = vec!["scan"];
    args.extend_from_slice(&common);
    let out = run_bin("todo_tracker", &args, &tree);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("todo_tracker/expected/scan_human.rc"))
    );
    assert_text_eq(
        "scan human",
        &normalize_at_timestamps(&normalized(&stdout(&out))),
        &fixture_text("todo_tracker/expected/scan_human.stdout"),
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn research_scheduler_parity_and_refusals() {
    let tmp = temp_dir("scheduler");
    let work = tmp.join("work");
    copy_dir(&fixtures().join("research_scheduler/input"), &work);
    let args = [
        "--coverage",
        "coverage.csv",
        "--summary",
        "summary.json",
        "--by-op",
        "by_op.csv",
        "--by-family",
        "by_family.csv",
        "--failures",
        "failures",
        "--priors",
        "priors.json",
        "--capabilities",
        "capabilities.json",
        "--out",
        "out/schedule.json",
        "--markdown",
        "out/schedule.md",
        "--hypergraph",
        "--hypergraph-out",
        "out/hypergraph.json",
        "--hypergraph-markdown",
        "out/hypergraph.md",
        "--refusal-graph",
        "--refusal-capabilities",
        "refusal_capabilities.json",
        "--sealed-refusals",
        "sealed_refusals.json",
        "--refusal-graph-out",
        "out/refusal.json",
        "--refusal-graph-markdown",
        "out/refusal.md",
    ];
    let out = run_bin("research_scheduler", &args, &work);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("research_scheduler/expected/run.rc"))
    );
    assert_text_eq(
        "scheduler stdout",
        &stdout(&out),
        &fixture_text("research_scheduler/expected/stdout.txt"),
    );
    assert_text_eq(
        "scheduler stderr",
        &stderr(&out),
        &fixture_text("research_scheduler/expected/stderr.txt"),
    );
    for rel in [
        "schedule.json",
        "schedule.md",
        "hypergraph.json",
        "hypergraph.md",
        "refusal.json",
        "refusal.md",
    ] {
        assert_text_eq(
            &format!("scheduler output {rel}"),
            &fs::read_to_string(work.join("out").join(rel)).unwrap(),
            &fixture_text(&format!("research_scheduler/expected/out/{rel}")),
        );
    }

    // missing input refusal: no output files are created.
    let refuse_work = tmp.join("refuse");
    copy_dir(&fixtures().join("research_scheduler/input"), &refuse_work);
    let out = run_bin(
        "research_scheduler",
        &[
            "--coverage",
            "missing.csv",
            "--out",
            "out/refuse.json",
            "--markdown",
            "out/refuse.md",
        ],
        &refuse_work,
    );
    assert_eq!(
        out.status.code(),
        Some(fixture_rc(
            "research_scheduler/expected/refuse_missing_coverage.rc"
        ))
    );
    assert_text_eq(
        "scheduler missing coverage stderr",
        &stderr(&out),
        &fixture_text("research_scheduler/expected/refuse_missing_coverage.stderr"),
    );
    assert!(!refuse_work.join("out/refuse.json").exists());
    assert!(!refuse_work.join("out/refuse.md").exists());

    // --refusal-only leaves schedule/hypergraph artifacts absent and writes only the refusal graph.
    let only = tmp.join("only");
    copy_dir(&fixtures().join("research_scheduler/input"), &only);
    let mut only_args = args.to_vec();
    only_args.push("--refusal-only");
    let out = run_bin("research_scheduler", &only_args, &only);
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("research_scheduler/expected/refusal_only.rc"))
    );
    assert_text_eq(
        "scheduler refusal-only stdout",
        &stdout(&out),
        &fixture_text("research_scheduler/expected/refusal_only.stdout"),
    );
    assert_text_eq(
        "scheduler refusal-only stderr",
        &stderr(&out),
        &fixture_text("research_scheduler/expected/refusal_only.stderr"),
    );
    for rel in [
        "schedule.json",
        "schedule.md",
        "hypergraph.json",
        "hypergraph.md",
        "refusal.json",
        "refusal.md",
    ] {
        let presence = fixture_text(&format!(
            "research_scheduler/expected/refusal_only_{rel}.presence"
        ));
        let target = only.join("out").join(rel);
        assert_eq!(
            target.exists(),
            presence.trim() == "present",
            "refusal-only presence {rel}"
        );
        if target.exists() {
            assert_text_eq(
                &format!("refusal-only output {rel}"),
                &fs::read_to_string(&target).unwrap(),
                &fixture_text(&format!(
                    "research_scheduler/expected/refusal_only_out/{rel}"
                )),
            );
        }
    }
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn agent_workflow_demo_parity() {
    let repo = repo_root();
    let root_text = fs::canonicalize(&repo)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let out = run_bin_with(
        "dev_agent_workflow_demo",
        &[],
        &repo,
        &[(
            "TEKMERION_TEKMERION_API_BIN",
            env!("CARGO_BIN_EXE_tekmerion_api"),
        )],
    );
    assert_eq!(
        out.status.code(),
        Some(fixture_rc("agent_workflow_demo/expected.rc"))
    );
    let normalized = stdout(&out).replace(&root_text, "<REPO>");
    assert_text_eq(
        "agent workflow stdout",
        &normalized,
        &fixture_text("agent_workflow_demo/expected.stdout"),
    );
    assert_text_eq(
        "agent workflow stderr",
        &stderr(&out),
        &fixture_text("agent_workflow_demo/expected.stderr"),
    );
}

#[test]
fn e2e_demo_parity_and_helpers() {
    let repo = repo_root();

    // Pure helpers: construct a minimal ELF64 object with a .text section,
    // flip one byte through `controlled_flip`, and verify the recorded facts.
    let obj = repo.join("research/evidence/x86.bignum_madd/object.o");
    let original = fs::read(&obj).unwrap();
    let tmp = temp_dir("e2e-helper");
    let copy = tmp.join("object.o");
    fs::write(&copy, &original).unwrap();
    let facts = dev_e2e_demo_demo::controlled_flip(&copy).expect("ELF .text flip");
    assert_eq!(facts.path, "bundle/object.o");
    assert_eq!(facts.section, ".text");
    assert_eq!(facts.original_bytes as usize, original.len());
    assert_eq!(facts.modified_bytes as usize, original.len());
    assert_eq!(facts.new_byte, facts.old_byte ^ 0xFF);
    assert_ne!(facts.original_sha256, facts.modified_sha256);
    let modified = fs::read(&copy).unwrap();
    assert_ne!(modified, original);
    assert_eq!(modified[facts.offset as usize] as i64, facts.new_byte);
    assert_eq!(
        facts.original_sha256,
        tekmerion::tools::sha256::hex(&original)
    );
    assert_eq!(
        facts.modified_sha256,
        tekmerion::tools::sha256::hex(&modified)
    );
    let _ = dev_e2e_demo_demo::elf_section(&original, ".text").unwrap();
    assert!(dev_e2e_demo_demo::elf_section(b"not-elf", ".text").is_err());

    // Probe-record cloning points the artifact path at the absolute copy and
    // writes deterministic sorted pretty JSON.
    let observation = tmp.join("observation.json");
    fs::write(
        &observation,
        "{\"schema\":\"bound-observation/v1\",\"task\":\"synthetic\",\"artifact\":{\"path\":\"old\",\"sha256\":\"oldsha\",\"bytes\":1}}",
    )
    .unwrap();
    let probe = tmp.join("probe.json");
    let cloned = dev_e2e_demo_demo::build_probe_record(&observation, &copy, &probe).unwrap();
    let expected_artifact = copy.to_string_lossy().into_owned();
    assert_eq!(
        cloned
            .get("artifact")
            .and_then(|v| v.get("path"))
            .and_then(|v| v.as_str()),
        Some(expected_artifact.as_str())
    );
    assert_eq!(
        cloned
            .get("artifact")
            .and_then(|v| v.get("sha256"))
            .and_then(|v| v.as_str()),
        Some("oldsha")
    );
    let probe_text = fs::read_to_string(&probe).unwrap();
    assert!(probe_text.contains("\"path\": \""));
    assert!(!probe_text.ends_with('\n'));

    // Sanitisation replaces both absolute and repo-relative workspace tokens.
    let fake_ws = repo.join(".bench/t11_131_7e/fake-ws");
    let fake_ws_text = fake_ws.to_string_lossy().into_owned();
    let tokens = dev_e2e_demo_demo::sanitize_tokens(&fake_ws_text, &repo);
    assert!(tokens.iter().any(|token| token == &fake_ws_text));
    assert!(tokens
        .iter()
        .any(|token| token == ".bench/t11_131_7e/fake-ws"));
    let seen = format!("saw {fake_ws_text}/bundle");
    assert_eq!(
        dev_e2e_demo_demo::sanitize(&seen, &tokens),
        "saw <workspace>/bundle"
    );

    // Full demo parity on the real source/bundle inputs (the current observation
    // record refuses at `admit-observation-real`; both Python and Rust stop there
    // and write the same partial log). No proof or kernel is run.
    let workspace = tmp.join("workspace");
    fs::create_dir_all(&workspace).unwrap();
    let ws_text = workspace.to_string_lossy().into_owned();
    let out = run_bin_with(
        "dev_e2e_demo",
        &["--workspace", &ws_text],
        &repo,
        &[(
            "TEKMERION_EVIDENCE_DIMENSIONS_BIN",
            env!("CARGO_BIN_EXE_evidence_dimensions"),
        )],
    );
    assert_eq!(out.status.code(), Some(fixture_rc("e2e_demo/expected.rc")));
    assert_text_eq(
        "e2e stdout",
        &stdout(&out).replace(&ws_text, "<WORKSPACE>"),
        &fixture_text("e2e_demo/expected.stdout"),
    );
    assert_text_eq(
        "e2e stderr",
        &stderr(&out).replace(&ws_text, "<WORKSPACE>"),
        &fixture_text("e2e_demo/expected.stderr"),
    );
    let log_text = fs::read_to_string(workspace.join("demo-log.json")).unwrap();
    assert_text_eq(
        "e2e demo-log.json",
        &log_text.replace(&ws_text, "<WORKSPACE>"),
        &fixture_text("e2e_demo/expected.demo-log.json"),
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn lifecycle_refusal_paths() {
    use lc::Lifecycle;
    let make = |deps: Vec<String>, at: &str| {
        lc::make_record(lc::RecordInput {
            statement_digest: lc::digest_text("statement"),
            object_digest: lc::digest_text("object"),
            certificate_digest: lc::digest_text("certificate"),
            semantics: "isa-v1".to_string(),
            checker: "checker-1".to_string(),
            assumptions: Vec::new(),
            defeaters: Vec::new(),
            dependencies: deps,
            declared_status: lc::STATE_CONSTRUCTED.to_string(),
            supersedes: None,
            artifact: None,
            created_at: at.to_string(),
            note: String::new(),
        })
        .unwrap()
    };
    let mut life = Lifecycle::new();
    let body = make(Vec::new(), "2026-12-11T00:00:01Z");
    let record = life.register(&body).unwrap();

    // admit before check is refused with the documented code.
    let error = life
        .admit(
            &record,
            Some(&lc::admission_for(&body)),
            "2026-12-11T00:00:02Z",
        )
        .unwrap_err();
    assert_eq!(error.code, lc::CODE_ILLEGAL_TRANSITION);

    // a verdict that is not checked is refused.
    let mut bad_verdict = lc::verdict_for(&body, "checked");
    bad_verdict.insert("outcome", J::str("refused"));
    let error = life
        .check(&record, &bad_verdict, "2026-12-11T00:00:03Z")
        .unwrap_err();
    assert_eq!(error.code, lc::CODE_VERDICT_NOT_CHECKED);

    // mismatched verdict identity is refused, then the genuine path admits.
    let mut wrong = lc::verdict_for(&body, "checked");
    wrong.insert("object_digest", J::str(lc::digest_text("other object")));
    let error = life
        .check(&record, &wrong, "2026-12-11T00:00:04Z")
        .unwrap_err();
    assert_eq!(error.code, lc::CODE_SUBSTITUTION);
    life.check(
        &record,
        &lc::verdict_for(&body, "checked"),
        "2026-12-11T00:00:05Z",
    )
    .unwrap();
    life.admit(
        &record,
        Some(&lc::admission_for(&body)),
        "2026-12-11T00:00:06Z",
    )
    .unwrap();
    assert!(life.is_valid(&record).unwrap());

    // dependency on an unknown record is refused at registration.
    let bad_dep = make(
        vec![lc::digest_text("missing dependency")],
        "2026-12-11T00:00:07Z",
    );
    let error = life.register(&bad_dep).unwrap_err();
    assert_eq!(error.code, lc::CODE_UNKNOWN_RECORD);

    // revoking makes the record stale and admission of stale evidence refuses.
    life.revoke(&record, "synthetic revocation", "2026-12-11T00:00:08Z")
        .unwrap();
    assert!(!life.is_valid(&record).unwrap());
    let error = life
        .admit(
            &record,
            Some(&lc::admission_for(&body)),
            "2026-12-11T00:00:09Z",
        )
        .unwrap_err();
    assert_eq!(error.code, lc::CODE_STALE_EVIDENCE);
}

#[test]
fn fixtures_are_compact_and_contain_no_python() {
    let root = fixtures();
    let mut files = 0usize;
    let mut total_bytes = 0u64;
    let mut max_bytes = 0u64;
    let mut max_path = String::new();
    let mut bad_files = Vec::new();
    fn walk(
        root: &Path,
        path: &Path,
        files: &mut usize,
        total_bytes: &mut u64,
        max_bytes: &mut u64,
        max_path: &mut String,
        bad_files: &mut Vec<String>,
    ) {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            let child = entry.path();
            if entry.file_type().unwrap().is_dir() {
                walk(
                    root,
                    &child,
                    files,
                    total_bytes,
                    max_bytes,
                    max_path,
                    bad_files,
                );
            } else {
                *files += 1;
                let size = entry.metadata().unwrap().len();
                *total_bytes += size;
                if size > *max_bytes {
                    *max_bytes = size;
                    *max_path = child
                        .strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned();
                }
                let rel = child
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                if rel.ends_with(".py") || rel.ends_with(".pyc") || rel.contains("answer.fed") {
                    bad_files.push(rel.clone());
                }
                if size > 8_388_608 {
                    bad_files.push(format!("over-8MiB:{rel}:{size}"));
                }
            }
        }
    }
    walk(
        &root,
        &root,
        &mut files,
        &mut total_bytes,
        &mut max_bytes,
        &mut max_path,
        &mut bad_files,
    );
    assert!(
        files > 100,
        "fixture file count unexpectedly small: {files}"
    );
    assert!(
        max_bytes < 8_388_608,
        "fixture too large: {max_path} {max_bytes}"
    );
    assert!(
        total_bytes < 8_000_000,
        "fixture tree too large: {total_bytes}"
    );
    assert!(bad_files.is_empty(), "fixture hygiene: {bad_files:?}");
}

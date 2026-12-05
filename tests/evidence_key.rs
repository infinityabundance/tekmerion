//! XCII.104 / T11.16.3 and T11.16.4 — typed evidence keys and revision binding.
//!
//! These tests drive the shipped generator's checker modes on synthetic tables,
//! so the behaviour under test is the same Python that writes the committed
//! evidence tables:
//!
//! * `two_rows_for_one_task_with_different_artifact_digests_are_not_admissible`
//!   — two observations of one task with different `artifact` components have
//!   different evidence keys, so admission refuses them even though the task
//!   name matches.
//! * `a_name_only_match_is_not_admissible` — observations with unavailable
//!   components share only the task name; admission refuses them.
//! * `a_stale_emitter_digest_is_not_currently_reproducible` — a row whose
//!   recorded emitter digest differs from the built emitter is not currently
//!   reproducible; a row recording the built digest is.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn generator() -> PathBuf {
    repo().join("tools/evidence_dimensions.py")
}

fn run_check(mode: &str, path: &Path) -> std::process::Output {
    Command::new("python3")
        .arg(generator())
        .arg(mode)
        .arg(path)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running python3 {} {mode}: {e}", generator().display()))
}

fn fixture(name: &str, body: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tekmerion-evidence-key-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let path = dir.join(name);
    fs::write(&path, body).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

fn stdout(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn hex_of(c: char) -> String {
    std::iter::repeat(c).take(64).collect()
}

const COMPONENTS: &str = "task,artifact,statement,certificate,semantics,dependencies\n";

#[test]
fn two_rows_for_one_task_with_different_artifact_digests_are_not_admissible() {
    let task = "arm.example.TASK_CORRECT";
    let artifact_a = hex_of('a');
    let artifact_b = hex_of('b');
    let other = hex_of('c');
    let body = format!(
        "{COMPONENTS}\
{task},{artifact_a},{other},{other},{other},{other}\n\
{task},{artifact_b},{other},{other},{other},{other}\n"
    );
    let path = fixture("different-artifacts.csv", &body);
    let out = run_check("--check-admission", &path);
    assert!(
        !out.status.success(),
        "admission must refuse two keys for one task; stdout:\n{}",
        stdout(&out)
    );
    let text = stdout(&out);
    assert!(
        text.contains("conflicting-evidence-keys"),
        "expected a conflicting-key refusal, got:\n{text}"
    );
}

#[test]
fn a_name_only_match_is_not_admissible() {
    let task = "arm.example.TASK_CORRECT";
    let unknown = "unknown";
    let body = format!(
        "{COMPONENTS}\
{task},{unknown},{unknown},{unknown},{unknown},{unknown}\n\
{task},{unknown},{unknown},{unknown},{unknown},{unknown}\n"
    );
    let path = fixture("name-only.csv", &body);
    let out = run_check("--check-admission", &path);
    assert!(
        !out.status.success(),
        "a shared task name must not be enough to admit; stdout:\n{}",
        stdout(&out)
    );
    let text = stdout(&out);
    assert!(
        text.contains("name-only-match"),
        "expected a name-only refusal, got:\n{text}"
    );
}

#[test]
fn identical_available_keys_are_admissible() {
    // Positive control: the checker is not vacuous.  Two observations with the
    // same available key are admitted.
    let task = "arm.example.TASK_CORRECT";
    let same = hex_of('d');
    let body = format!(
        "{COMPONENTS}\
{task},{same},{same},{same},{same},{same}\n\
{task},{same},{same},{same},{same},{same}\n"
    );
    let path = fixture("identical-keys.csv", &body);
    let out = run_check("--check-admission", &path);
    assert!(
        out.status.success(),
        "identical available keys must be admitted; stdout:\n{}",
        stdout(&out)
    );
    assert!(stdout(&out).contains("admitted 1"));
}

#[test]
fn a_stale_emitter_digest_is_not_currently_reproducible() {
    let emitted = hex_of('1');
    let bytes = hex_of('2');
    let header = "task,emission_path,emitted_sha256,audit_sha256,matches,command,\
compiler_revision,emitter_sha256,emitter_bytes_sha256\n";
    let task = "arm.example.TASK_CORRECT";

    // The emitter the generator will hash: target/debug/emit.
    let emit = repo().join("target/debug/emit");
    let bytes_on_disk = fs::read(&emit)
        .unwrap_or_else(|e| panic!("{} (build the emit bin first): {e}", emit.display()));
    let current = tekmerion::tools::sha256::hex(&bytes_on_disk);

    let good =
        format!("{header}{task},standard,{emitted},{emitted},yes,cmd,rev,{current},{bytes}\n");
    let good_out = run_check("--check-emission", &fixture("emission-current.csv", &good));
    assert!(
        good_out.status.success(),
        "the built emitter digest must be reproducible; stdout:\n{}",
        stdout(&good_out)
    );

    let stale = hex_of('0');
    assert_ne!(stale, current);
    let bad = format!("{header}{task},standard,{emitted},{emitted},yes,cmd,rev,{stale},{bytes}\n");
    let bad_out = run_check("--check-emission", &fixture("emission-stale.csv", &bad));
    assert!(
        !bad_out.status.success(),
        "a stale emitter digest must not be currently reproducible; stdout:\n{}",
        stdout(&bad_out)
    );
    assert!(
        stdout(&bad_out).contains("stale-emitter-digest"),
        "expected a stale-emitter reason, got:\n{}",
        stdout(&bad_out)
    );
}

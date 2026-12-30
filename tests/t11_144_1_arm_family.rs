//! T11.144.1 — task-driven ARM emission reaches the shared `cmul` and `tomont`
//! constructors.
//!
//! The shared `BIGNUM_OPS` registry admits `cmul` and `tomont` on both
//! architectures, and the ARM build path decodes `NatConstantMulMod` /
//! `NatForwardMont` postconditions.  Before T11.144.1 a task-driven emission
//! (no `--object` override) still refused with "not an ARM bignum task id"
//! because `arm_family` omitted the two shared tokens.  These tests build a
//! minimal repository-shaped fixture and exercise `--task ... --plan-only`
//! through the real emitter binary, so the task-id path reaches the registered
//! route.  No benchmark tree or proof file is read.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static SEQ: AtomicU32 = AtomicU32::new(0);

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Tmp {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let p =
            std::env::temp_dir().join(format!("tek-t111441-{}-{}-{}", std::process::id(), tag, n));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture(name: &str) -> PathBuf {
    repo().join("tests/fixtures/tomont").join(name)
}

fn json_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn cmul_query() -> String {
    r#"`!z c x a pc.
        nonoverlapping (word pc,0x11c) (z,8 * 6)
        ==> ensures arm
             (\s. aligned_bytes_loaded s (word pc) bignum_cmul_devfam_mc /\
                  read PC s = word pc /\
                  C_ARGUMENTS [z; c; x] s /\
                  bignum_from_memory (x,6) s = a)
             (\s. read PC s = word (pc + 0x118) /\
                  (a < p_cmul_devfam
                   ==> bignum_from_memory (z,6) s = (val c * a) MOD p_cmul_devfam))
             (MAYCHANGE [PC; X1; X2; X3; X4; X5; X6; X7; X8; X9; X10; X11] ,,
              MAYCHANGE [memory :> bignum(z,6)] ,,
              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`"#
        .to_string()
}

/// Build a minimal repository-shaped tree with `.bench/problems.json` and the
/// two fixture objects under one ARM family directory.  `repo_root()` in the
/// emitter resolves to this tree because the emitter runs with this cwd and
/// `tools/` plus `Cargo.toml` exist there.
fn make_repo(query_tomont: &str) -> Tmp {
    let tmp = Tmp::new("repo");
    let root = tmp.path();
    fs::create_dir_all(root.join("tools")).unwrap();
    fs::write(root.join("Cargo.toml"), "").unwrap();
    let arm_dir = root.join(".bench/s2n-bignum/arm/devfam");
    fs::create_dir_all(&arm_dir).unwrap();
    for name in ["bignum_cmul_devfam.o", "bignum_tomont_devfam.o"] {
        fs::copy(fixture("bignum_tomont_devfam.o"), arm_dir.join(name)).unwrap();
    }
    let problems = format!(
        concat!(
            "{{",
            "\"arm.bignum_cmul_devfam.BIGNUM_CMUL_DEVFAM_CORRECT\":",
            "{{\"query\":\"{}\",\"json\":{{\"theorem_name\":\"BIGNUM_CMUL_DEVFAM_CORRECT\"}}}},",
            "\"arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT\":",
            "{{\"query\":\"{}\",\"json\":{{\"theorem_name\":\"BIGNUM_TOMONT_DEVFAM_CORRECT\"}}}}",
            "}}"
        ),
        json_escape(&cmul_query()),
        json_escape(query_tomont)
    );
    fs::create_dir_all(root.join(".bench")).unwrap();
    fs::write(root.join(".bench/problems.json"), problems).unwrap();
    tmp
}

fn run_plan_only(root: &Path, task: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_emit"))
        .args(["--task", task, "--plan-only", "--develop"])
        .current_dir(root)
        .env_remove("TEKMERION_PROBLEMS")
        .output()
        .expect("run emitter")
}

fn describe(out: &std::process::Output) -> String {
    format!(
        "status={:?}\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn task_driven_arm_cmul_reaches_constant_multiply_route() {
    let query_tomont = fs::read_to_string(fixture("query_tomont_devfam.txt")).unwrap();
    let tmp = make_repo(&query_tomont);
    let out = run_plan_only(
        tmp.path(),
        "arm.bignum_cmul_devfam.BIGNUM_CMUL_DEVFAM_CORRECT",
    );
    let text = describe(&out);
    assert!(out.status.success(), "plan-only failed: {text}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("ROUTE_SELECTION basis=conclusion class=const-mul-mod"),
        "constant-multiply route not selected: {text}"
    );
    assert!(
        stdout.contains("ROUTE_REASON reason=const-mul-mod"),
        "constant-multiply reason missing: {text}"
    );
    assert!(
        stdout.contains(
            "PLAN_ONLY arch=arm task=arm.bignum_cmul_devfam.BIGNUM_CMUL_DEVFAM_CORRECT op=cmul"
        ),
        "plan-only summary missing: {text}"
    );
}

#[test]
fn task_driven_arm_tomont_reaches_forward_mont_route() {
    let query_tomont = fs::read_to_string(fixture("query_tomont_devfam.txt")).unwrap();
    let tmp = make_repo(&query_tomont);
    let out = run_plan_only(
        tmp.path(),
        "arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT",
    );
    let text = describe(&out);
    assert!(out.status.success(), "plan-only failed: {text}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("ROUTE_SELECTION basis=conclusion class=forward-mont"),
        "forward-mont route not selected: {text}"
    );
    assert!(
        stdout.contains("ROUTE_REASON reason=forward-mont"),
        "forward-mont reason missing: {text}"
    );
    assert!(
        stdout.contains(
            "PLAN_ONLY arch=arm task=arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT op=tomont"
        ),
        "plan-only summary missing: {text}"
    );
}

#[test]
fn unknown_arm_operation_tokens_still_refuse() {
    let query_tomont = fs::read_to_string(fixture("query_tomont_devfam.txt")).unwrap();
    let tmp = make_repo(&query_tomont);
    for task in [
        "arm.bignum_cmulx_devfam.BIGNUM_CMULX_DEVFAM_CORRECT",
        "arm.bignum_tomontx_devfam.BIGNUM_TOMONTX_DEVFAM_CORRECT",
    ] {
        let out = run_plan_only(tmp.path(), task);
        let text = describe(&out);
        assert!(!out.status.success(), "unknown op admitted: {task}: {text}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("not a bignum"),
            "refusal was not at the operation registry: {text}"
        );
    }
}

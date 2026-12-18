//! Focused routing and plan-only checks for the generic `tomont` family token
//! (T11.118.3).
//!
//! The CLI registry admits `tomont` generically for both architectures; the
//! route itself is selected from the parsed `NatForwardMont` conclusion and
//! prints `ROUTE_SELECTION basis=conclusion class=forward-mont`.  `--plan-only`
//! builds that route and returns 0 without writing an answer.  Wrong or
//! unknown operation tokens still refuse, and a wrong explicit `--op` cannot
//! derive a family from the object.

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
            std::env::temp_dir().join(format!("tek-t1111183-{}-{}-{}", std::process::id(), tag, n));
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

fn run(binary: &str, args: &[&std::ffi::OsStr]) -> std::process::Output {
    Command::new(binary)
        .args(args)
        .current_dir(repo())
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

fn assert_plan_only_forward_mont(
    binary: &str,
    arch: &str,
    task: &str,
    theorem: &str,
    query: &str,
    object: &str,
) {
    let tmp = Tmp::new("plan");
    let out_path = tmp.path().join("plan.answer");
    let query = fixture(query);
    let object = fixture(object);
    let args = [
        std::ffi::OsStr::new("--task"),
        std::ffi::OsStr::new(task),
        std::ffi::OsStr::new("--query"),
        query.as_os_str(),
        std::ffi::OsStr::new("--object"),
        object.as_os_str(),
        std::ffi::OsStr::new("--theorem"),
        std::ffi::OsStr::new(theorem),
        std::ffi::OsStr::new("--dev-object-root"),
        std::ffi::OsStr::new("tests/fixtures/tomont"),
        std::ffi::OsStr::new("--plan-only"),
        std::ffi::OsStr::new("--out"),
        out_path.as_os_str(),
    ];
    let result = run(binary, &args);
    let text = describe(&result);
    assert!(result.status.success(), "plan-only failed: {text}");
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(
        stdout.contains("ROUTE_SELECTION basis=conclusion class=forward-mont"),
        "forward-mont route not selected: {text}"
    );
    assert!(
        stdout.contains("ROUTE_REASON reason=forward-mont"),
        "forward-mont reason missing: {text}"
    );
    assert!(
        stdout.contains(&format!("PLAN_ONLY arch={arch} task={task} op=tomont")),
        "plan-only summary missing: {text}"
    );
    assert!(
        !out_path.exists(),
        "--plan-only must not write an answer: {}",
        out_path.display()
    );

    // `--plan-only` makes `--out` optional; the route is unchanged.
    let no_out = run(
        binary,
        &[
            std::ffi::OsStr::new("--task"),
            std::ffi::OsStr::new(task),
            std::ffi::OsStr::new("--query"),
            query.as_os_str(),
            std::ffi::OsStr::new("--object"),
            object.as_os_str(),
            std::ffi::OsStr::new("--theorem"),
            std::ffi::OsStr::new(theorem),
            std::ffi::OsStr::new("--dev-object-root"),
            std::ffi::OsStr::new("tests/fixtures/tomont"),
            std::ffi::OsStr::new("--plan-only"),
        ],
    );
    assert!(
        no_out.status.success(),
        "plan-only without --out failed: {}",
        describe(&no_out)
    );
    assert!(
        String::from_utf8_lossy(&no_out.stdout)
            .contains("ROUTE_SELECTION basis=conclusion class=forward-mont"),
        "route changed without --out: {}",
        describe(&no_out)
    );
}

#[test]
fn arm_plan_only_tomont_selects_forward_mont() {
    assert_plan_only_forward_mont(
        env!("CARGO_BIN_EXE_emit"),
        "arm",
        "arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT",
        "BIGNUM_TOMONT_DEVFAM_CORRECT",
        "query_tomont_devfam.txt",
        "bignum_tomont_devfam.o",
    );
}

#[test]
fn x86_plan_only_tomont_selects_forward_mont() {
    assert_plan_only_forward_mont(
        env!("CARGO_BIN_EXE_emit_x86"),
        "x86",
        "x86.bignum_tomont_devfamx.BIGNUM_TOMONT_DEVFAMX_CORRECT",
        "BIGNUM_TOMONT_DEVFAMX_CORRECT",
        "query_tomont_x86_devfamx.txt",
        "bignum_tomont_devfamx.o",
    );
}

#[test]
fn unknown_and_prefix_tomont_like_operations_still_refuse() {
    let binary = env!("CARGO_BIN_EXE_emit");
    let query = fixture("query_tomont_devfam.txt");
    let object = fixture("bignum_tomont_devfam.o");
    let tmp = Tmp::new("refuse");
    for (task, theorem) in [
        (
            "arm.bignum_tomnot_devfam.BIGNUM_TOMNOT_DEVFAM_CORRECT",
            "BIGNUM_TOMNOT_DEVFAM_CORRECT",
        ),
        (
            "arm.bignum_tomonts_devfam.BIGNUM_TOMONTS_DEVFAM_CORRECT",
            "BIGNUM_TOMONTS_DEVFAM_CORRECT",
        ),
        (
            "arm.bignum_tomontx_devfam.BIGNUM_TOMONTX_DEVFAM_CORRECT",
            "BIGNUM_TOMONTX_DEVFAM_CORRECT",
        ),
    ] {
        let out_path = tmp.path().join("refused.answer");
        let result = run(
            binary,
            &[
                std::ffi::OsStr::new("--task"),
                std::ffi::OsStr::new(task),
                std::ffi::OsStr::new("--query"),
                query.as_os_str(),
                std::ffi::OsStr::new("--object"),
                object.as_os_str(),
                std::ffi::OsStr::new("--theorem"),
                std::ffi::OsStr::new(theorem),
                std::ffi::OsStr::new("--dev-object-root"),
                std::ffi::OsStr::new("tests/fixtures/tomont"),
                std::ffi::OsStr::new("--plan-only"),
                std::ffi::OsStr::new("--out"),
                out_path.as_os_str(),
            ],
        );
        let text = describe(&result);
        assert!(
            !result.status.success(),
            "unknown op admitted: {task}: {text}"
        );
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("not a bignum"),
            "refusal was not at the operation registry: {text}"
        );
        assert!(!out_path.exists(), "refused plan wrote output: {text}");
    }
}

#[test]
fn wrong_explicit_operation_refuses() {
    let binary = env!("CARGO_BIN_EXE_emit");
    let query = fixture("query_tomont_devfam.txt");
    let object = fixture("bignum_tomont_devfam.o");
    let tmp = Tmp::new("wrong-op");
    let out_path = tmp.path().join("wrong.answer");
    let result = run(
        binary,
        &[
            std::ffi::OsStr::new("--task"),
            std::ffi::OsStr::new("arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT"),
            std::ffi::OsStr::new("--op"),
            std::ffi::OsStr::new("tomnot"),
            std::ffi::OsStr::new("--query"),
            query.as_os_str(),
            std::ffi::OsStr::new("--object"),
            object.as_os_str(),
            std::ffi::OsStr::new("--theorem"),
            std::ffi::OsStr::new("BIGNUM_TOMONT_DEVFAM_CORRECT"),
            std::ffi::OsStr::new("--dev-object-root"),
            std::ffi::OsStr::new("tests/fixtures/tomont"),
            std::ffi::OsStr::new("--plan-only"),
            std::ffi::OsStr::new("--out"),
            out_path.as_os_str(),
        ],
    );
    let text = describe(&result);
    assert!(!result.status.success(), "wrong --op admitted: {text}");
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("cannot derive an ARM family"),
        "wrong --op refusal was not the family derivation: {text}"
    );
    assert!(!out_path.exists(), "wrong --op wrote output: {text}");
}

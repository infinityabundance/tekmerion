//! T11.50.1 (second milestone): object-driven construction for the ARM
//! arithmetic family.
//!
//! Construction no longer requires a benchmark task id.  When `--object`,
//! `--query` and `--theorem` are all supplied, `emit` disassembles the named
//! ELF object, reads the formal query from the file, and derives the family
//! and operation from the object/query/`--op` rather than from a task id.
//! `--task` is optional in exactly that case; a partial external specification
//! is still rejected.
//!
//! These tests drive the real CLI in a hermetic temporary repository root
//! materialised from the committed `tests/fixtures/` inputs, so they do not
//! depend on the live `.bench` tree:
//!
//! * the object-driven generic `arm.bignum_add` build reproduces the recorded
//!   full-bridge answer byte for byte (SHA-256 and length pinned below).  It
//!   carries no benchmark task id, so XCII.301 does not switch it to the
//!   dependency-addressed default that the `--task` path now uses;
//! * the object-driven fixed-width `arm.bignum_add_p256` build is byte-equal to
//!   the default `--task` build and the tracked reference answer;
//! * an `--object` that does not exist is an error, never a fallback; and a
//!   `--task`-less invocation missing any of the three external inputs is
//!   rejected before construction.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use tekmerion::tools::{corpus, json, sha256};

static SEQ: AtomicU32 = AtomicU32::new(0);

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Tmp {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let p =
            std::env::temp_dir().join(format!("tek-xcii272-{}-{}-{}", std::process::id(), tag, n));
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

/// Build a temporary repository root the emitter CLI can resolve.  It mirrors
/// `tests/xcii271_external_spec.rs`: the committed bench inputs, the two
/// tracked library texts, and a stub `Cargo.toml` so `guard::repo_root()` stops
/// here.  No `problems.json` is written unless a test needs the default path.
fn hermetic_root(tag: &str) -> Tmp {
    let tmp = Tmp::new(tag);
    let fixtures = repo().join("tests/fixtures");
    corpus::materialise_bench_inputs(&fixtures, tmp.path())
        .unwrap_or_else(|e| panic!("missing fixture bench {}: {e}", fixtures.display()));

    fs::create_dir_all(tmp.path().join("tools")).unwrap();
    for name in ["csat_lib.ml", "bridge.ml"] {
        let from = repo().join("tools").join(name);
        fs::copy(&from, tmp.path().join("tools").join(name))
            .unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    }

    fs::write(tmp.path().join("Cargo.toml"), "").unwrap();
    fs::create_dir_all(tmp.path().join(".bench")).unwrap();
    tmp
}

/// The problem-set query and theorem name, used here only to produce the
/// external files whose effect is under test.
fn query_and_theorem(problems: &Path, task: &str) -> (String, String) {
    let bytes = fs::read(problems).unwrap();
    let parsed = json::parse(&bytes).unwrap();
    let entry = parsed
        .get(task)
        .unwrap_or_else(|| panic!("{task} missing from {}", problems.display()));
    let query = entry
        .get("query")
        .and_then(json::Json::as_str)
        .expect("query")
        .to_string();
    let theorem = entry
        .get("json")
        .and_then(|j| j.get("theorem_name"))
        .and_then(json::Json::as_str)
        .expect("theorem_name")
        .to_string();
    (query, theorem)
}

fn run(bin: &str, root: &Path, args: &[&std::ffi::OsStr]) -> Output {
    Command::new(bin)
        .args(args)
        .current_dir(root)
        .env_remove("TEKMERION_PROBLEMS")
        .output()
        .unwrap_or_else(|e| panic!("cannot run {bin}: {e}"))
}

fn describe(out: &Output) -> String {
    format!(
        "status={:?}\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// XCII.304: the dependency rule is structural and task-id independent, so the
/// object-driven answer (no benchmark task id) now takes the reduced
/// dependency-addressed form too: `arm.bignum_add` is a
/// `DependencySelection::Empty` task (29473 B, `8daa5155…`, judged `OK` in
/// `research/receipts/xcii299-dependency-assembly-sample.md`).  Before XCII.304
/// this anchor was the full-bridge `fec6d538…` (376129 B), which XCII.301 kept
/// for the object-driven path only because it carried no allow-listed task id.
const ADD_ANCHOR_SHA256: &str = "8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14";
const ADD_ANCHOR_LEN: usize = 29_473;

#[test]
fn generic_add_object_driven_reproduces_the_default_answer() {
    let bin = env!("CARGO_BIN_EXE_emit");
    let root = hermetic_root("generic");

    // The committed query fixture is pinned to the live query when the live
    // bench is present, so the object-driven input cannot drift silently.
    let query_fixture = repo().join("tests/fixtures/xcii272/generic_add_query.txt");
    let query =
        fs::read(&query_fixture).unwrap_or_else(|e| panic!("{}: {e}", query_fixture.display()));
    let live_query =
        repo().join(".bench/xcii91/reemit/arm.bignum_add.BIGNUM_ADD_CORRECT/query.txt");
    if live_query.is_file() {
        let live = fs::read(&live_query).unwrap();
        assert_eq!(
            query,
            live,
            "committed generic-add query is not byte-identical to {}",
            live_query.display()
        );
    }

    let query_path = root.path().join("query.txt");
    fs::write(&query_path, &query).unwrap();
    let object = root
        .path()
        .join(".bench/s2n-bignum/arm/generic/bignum_add.o");
    assert!(object.is_file(), "missing {}", object.display());
    let out = root.path().join("generic.tactic");

    // No `--task`: the object, query, theorem and operation carry the build.
    let emitted = run(
        bin,
        root.path(),
        &[
            std::ffi::OsStr::new("--object"),
            object.as_os_str(),
            std::ffi::OsStr::new("--query"),
            query_path.as_os_str(),
            std::ffi::OsStr::new("--theorem"),
            std::ffi::OsStr::new("BIGNUM_ADD_CORRECT"),
            std::ffi::OsStr::new("--op"),
            std::ffi::OsStr::new("add"),
            std::ffi::OsStr::new("--mode"),
            std::ffi::OsStr::new("answer"),
            std::ffi::OsStr::new("--out"),
            out.as_os_str(),
        ],
    );
    assert!(
        emitted.status.success(),
        "object-driven emit failed: {}",
        describe(&emitted)
    );

    let bytes = fs::read(&out).unwrap();
    assert_eq!(
        bytes.len(),
        ADD_ANCHOR_LEN,
        "object-driven generic add length differs from the default answer"
    );
    assert_eq!(
        sha256::hex(&bytes),
        ADD_ANCHOR_SHA256,
        "object-driven generic add does not reproduce the default answer"
    );
    // The label is the theorem name, not a fabricated benchmark task id.
    let stdout = String::from_utf8_lossy(&emitted.stdout);
    assert!(
        stdout.contains("task=BIGNUM_ADD_CORRECT"),
        "object-driven label is not the theorem name: {}",
        describe(&emitted)
    );
    assert!(
        !stdout.contains("task=arm.bignum_add."),
        "object-driven build fabricated a benchmark task id: {}",
        describe(&emitted)
    );

    // Control: a non-existent object is an error, never a fallback to the
    // query-derived or corpus object.
    let missing = root.path().join(".bench/s2n-bignum/arm/generic/nope.o");
    let missing_out = root.path().join("missing.tactic");
    let refused = run(
        bin,
        root.path(),
        &[
            std::ffi::OsStr::new("--object"),
            missing.as_os_str(),
            std::ffi::OsStr::new("--query"),
            query_path.as_os_str(),
            std::ffi::OsStr::new("--theorem"),
            std::ffi::OsStr::new("BIGNUM_ADD_CORRECT"),
            std::ffi::OsStr::new("--op"),
            std::ffi::OsStr::new("add"),
            std::ffi::OsStr::new("--mode"),
            std::ffi::OsStr::new("answer"),
            std::ffi::OsStr::new("--out"),
            missing_out.as_os_str(),
        ],
    );
    assert!(
        !refused.status.success(),
        "a non-existent --object was accepted (fallback): {}",
        describe(&refused)
    );
    assert!(
        !missing_out.exists(),
        "a refused build still wrote {}",
        missing_out.display()
    );

    // Control: `--task` is optional only when all three external inputs are
    // present.  Dropping `--theorem` must be refused by argument parsing.
    let partial = run(
        bin,
        root.path(),
        &[
            std::ffi::OsStr::new("--object"),
            object.as_os_str(),
            std::ffi::OsStr::new("--query"),
            query_path.as_os_str(),
            std::ffi::OsStr::new("--op"),
            std::ffi::OsStr::new("add"),
            std::ffi::OsStr::new("--mode"),
            std::ffi::OsStr::new("answer"),
            std::ffi::OsStr::new("--out"),
            root.path().join("partial.tactic").as_os_str(),
        ],
    );
    assert!(
        !partial.status.success(),
        "a partial external specification was accepted: {}",
        describe(&partial)
    );
    assert!(
        String::from_utf8_lossy(&partial.stderr).contains("--task is required"),
        "the partial-spec refusal did not name --task: {}",
        describe(&partial)
    );
}

#[test]
fn fixed_width_add_object_driven_matches_the_default_answer() {
    let bin = env!("CARGO_BIN_EXE_emit");
    let problems = repo().join("tests/fixtures/problems.json");
    assert!(problems.is_file(), "missing {}", problems.display());
    let task = "arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT";
    let (query, theorem) = query_and_theorem(&problems, task);

    let root = hermetic_root("p256");
    // The default path reads the problem set; the object-driven path does not.
    fs::copy(&problems, root.path().join(".bench/problems.json")).unwrap();
    let query_path = root.path().join("query.txt");
    fs::write(&query_path, query.as_bytes()).unwrap();
    let object = root
        .path()
        .join(".bench/s2n-bignum/arm/p256/bignum_add_p256.o");
    assert!(object.is_file(), "missing {}", object.display());

    let default_out = root.path().join("default.tactic");
    let default = run(
        bin,
        root.path(),
        &[
            std::ffi::OsStr::new("--task"),
            std::ffi::OsStr::new(task),
            std::ffi::OsStr::new("--mode"),
            std::ffi::OsStr::new("answer"),
            std::ffi::OsStr::new("--out"),
            default_out.as_os_str(),
        ],
    );
    assert!(
        default.status.success(),
        "default emit failed: {}",
        describe(&default)
    );

    let object_out = root.path().join("object.tactic");
    let object_driven = run(
        bin,
        root.path(),
        &[
            std::ffi::OsStr::new("--object"),
            object.as_os_str(),
            std::ffi::OsStr::new("--query"),
            query_path.as_os_str(),
            std::ffi::OsStr::new("--theorem"),
            std::ffi::OsStr::new(theorem.as_str()),
            std::ffi::OsStr::new("--op"),
            std::ffi::OsStr::new("add"),
            std::ffi::OsStr::new("--mode"),
            std::ffi::OsStr::new("answer"),
            std::ffi::OsStr::new("--out"),
            object_out.as_os_str(),
        ],
    );
    assert!(
        object_driven.status.success(),
        "object-driven emit failed: {}",
        describe(&object_driven)
    );

    let want = fs::read(&default_out).unwrap();
    let got = fs::read(&object_out).unwrap();
    assert_eq!(
        got, want,
        "{task}: object-driven output differs from the default task-id output"
    );
    let reference = repo().join("tests/fixtures/answers/arm/bignum_add_p256.answer.txt");
    let reference = fs::read(&reference).unwrap_or_else(|e| panic!("{}: {e}", reference.display()));
    assert_eq!(
        got, reference,
        "{task}: object-driven output differs from the tracked answer"
    );
}

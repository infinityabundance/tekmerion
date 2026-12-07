//! T11.50.1.5 (XCII.274): object-driven construction for the x86 arithmetic
//! family.
//!
//! Mirrors `tests/xcii272_object_driven.rs` for x86: construction no longer
//! requires a benchmark task id.  When `--object`, `--query` and `--theorem`
//! are all supplied, `emit_x86` disassembles the named ELF object, reads the
//! formal query from the file, and derives the family and operation from the
//! object/query/`--op` rather than from a task id.  `--task` is optional in
//! exactly that case; a partial external specification is still rejected.
//!
//! These tests drive the real CLI in a hermetic temporary repository root
//! materialised from the committed `tests/fixtures/` inputs, so they do not
//! depend on the live `.bench` tree:
//!
//! * the object-driven generic `x86.bignum_add` build reproduces the recorded
//!   full-bridge answer byte for byte (SHA-256 and length pinned below);
//! * the object-driven build (no benchmark task id) is *not* switched by
//!   XCII.301, while the `--task` default for this judge-validated task is the
//!   dependency-addressed reduced answer (pinned below);
//! * a non-existent `--object` is an error, never a fallback; and a
//!   `--task`-less invocation missing any of the three external inputs is
//!   rejected before construction.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use tekmerion::tools::{corpus, sha256};

static SEQ: AtomicU32 = AtomicU32::new(0);

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Tmp {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let p =
            std::env::temp_dir().join(format!("tek-xcii274-{}-{}-{}", std::process::id(), tag, n));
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
/// `tests/xcii272_object_driven.rs`: the committed bench inputs, the two
/// tracked library texts, and a stub `Cargo.toml` so `guard::repo_root()` stops
/// here.  `problems.json` is written only by the test that needs the default
/// path.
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

/// JSON string escaping for the one-entry problems fixture written at runtime.
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// XCII.304: the dependency rule is structural and task-id independent, so the
/// object-driven answer (no benchmark task id) now takes the reduced
/// dependency-addressed form too: `x86.bignum_add` is a
/// `DependencySelection::Empty` task (25,663 B, `2b098f22…`, judged `OK` in
/// `research/receipts/xcii299-dependency-assembly-sample.md`).  Before XCII.304
/// this anchor was the full-bridge `04a6a56e…` (372319 B), which XCII.301 kept
/// for the object-driven path only because it carried no allow-listed task id.
const ADD_ANCHOR_SHA256: &str = "2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d";
const ADD_ANCHOR_LEN: usize = 25_663;

/// XCII.301: the `--task` default for this judge-validated task is the
/// dependency-addressed reduced answer.  Since XCII.304 the object-driven path
/// takes the same structural `Empty` rule, so both paths emit these bytes.
const DEP_REDUCED_SHA256: &str = "2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d";
const DEP_REDUCED_LEN: usize = 25_663;

const TASK: &str = "x86.bignum_add.BIGNUM_ADD_CORRECT";

#[test]
fn generic_add_object_driven_reproduces_the_default_answer() {
    let bin = env!("CARGO_BIN_EXE_emit_x86");
    let root = hermetic_root("generic");

    // The committed query fixture is pinned to the live query when the live
    // bench is present, so the object-driven input cannot drift silently.
    let query_fixture = repo().join("tests/fixtures/xcii274/x86_generic_add_query.txt");
    let query =
        fs::read(&query_fixture).unwrap_or_else(|e| panic!("{}: {e}", query_fixture.display()));
    let live_query = repo().join(".bench/xcii96/wd/x86.bignum_add.BIGNUM_ADD_CORRECT/query.txt");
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
        .join(".bench/s2n-bignum/x86/generic/bignum_add.o");
    assert!(object.is_file(), "missing {}", object.display());
    // Pin the committed object to the live one when the live bench is present.
    let live_object = repo().join(".bench/s2n-bignum/x86/generic/bignum_add.o");
    if live_object.is_file() {
        assert_eq!(
            fs::read(&object).unwrap(),
            fs::read(&live_object).unwrap(),
            "committed generic-add object is not byte-identical to {}",
            live_object.display()
        );
    }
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
        !stdout.contains("task=x86.bignum_add."),
        "object-driven build fabricated a benchmark task id: {}",
        describe(&emitted)
    );

    // The default `--task` path reads the problem set; write the one-entry
    // corpus from the same query.  XCII.301 switched this task's default to the
    // dependency-addressed answer; XCII.304 applies the same structural `Empty`
    // rule to the object-driven build (no task id), so both emit reduced bytes.
    let problems = format!(
        "{{\n  \"{TASK}\": {{\n    \"query\": \"{}\",\n    \"json\": {{ \"theorem_name\": \"BIGNUM_ADD_CORRECT\" }}\n  }}\n}}\n",
        json_escape(&String::from_utf8(query).unwrap())
    );
    fs::write(root.path().join(".bench/problems.json"), problems).unwrap();
    let default_out = root.path().join("default.tactic");
    let default = run(
        bin,
        root.path(),
        &[
            std::ffi::OsStr::new("--task"),
            std::ffi::OsStr::new(TASK),
            std::ffi::OsStr::new("--mode"),
            std::ffi::OsStr::new("answer"),
            std::ffi::OsStr::new("--out"),
            default_out.as_os_str(),
        ],
    );
    assert!(
        default.status.success(),
        "default --task emit failed: {}",
        describe(&default)
    );
    let default_bytes = fs::read(&default_out).unwrap();
    assert_eq!(
        default_bytes.len(),
        DEP_REDUCED_LEN,
        "{TASK}: the --task default is not the XCII.301 reduced answer"
    );
    assert_eq!(
        sha256::hex(&default_bytes),
        DEP_REDUCED_SHA256,
        "{TASK}: the --task default is not the XCII.301 reduced answer"
    );
    // XCII.304: the structural rule is task-id independent, so the object-driven
    // emission must equal the `--task` default (both are the `Empty` reduction).
    assert_eq!(
        default_bytes, bytes,
        "{TASK}: the task-id default and the object-driven answer must agree under XCII.304"
    );

    // Control: a non-existent object is an error, never a fallback to the
    // query-derived or corpus object.
    let missing = root.path().join(".bench/s2n-bignum/x86/generic/nope.o");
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
    // present.  Dropping `--object` must be refused by argument parsing.
    let no_object = run(
        bin,
        root.path(),
        &[
            std::ffi::OsStr::new("--query"),
            query_path.as_os_str(),
            std::ffi::OsStr::new("--theorem"),
            std::ffi::OsStr::new("BIGNUM_ADD_CORRECT"),
            std::ffi::OsStr::new("--op"),
            std::ffi::OsStr::new("add"),
            std::ffi::OsStr::new("--mode"),
            std::ffi::OsStr::new("answer"),
            std::ffi::OsStr::new("--out"),
            root.path().join("no-object.tactic").as_os_str(),
        ],
    );
    assert!(
        !no_object.status.success(),
        "a --task-less invocation without --object was accepted: {}",
        describe(&no_object)
    );
    assert!(
        String::from_utf8_lossy(&no_object.stderr).contains("--task is required"),
        "the missing-object refusal did not name --task: {}",
        describe(&no_object)
    );

    // Control: dropping `--theorem` is likewise refused by argument parsing.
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

//! Focused checks for the decoded x86 shift-cancel construction on the two
//! `bignum_demont_p384` benchmark targets (T11.108.1).
//!
//! The construction is keyed on decoded instructions and the decoder's
//! constants:
//!
//! * `mov dest,src; shl s; add dest,src` triples give the shift `s` and the
//!   factor `2^s + 1` (`s = 32`, factor `4294967297` for these objects);
//! * a `mov`/`movabs` immediate `C` with `((2^s + 1) * C) MOD 2^64 = 1` gives
//!   the cancellation constant (`18446744069414584321` here);
//! * the statement's `MAYCHANGE` register footprint must name only registers
//!   the decoded slice writes plus ABI argument registers.
//!
//! No task id or modulus symbol participates.  The live object/query inputs are
//! under the git-ignored `.bench` tree; when that bench is absent these checks
//! print why they could not run (they never silently pass a claim they did not
//! check).

use std::ffi::OsStr;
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
            std::env::temp_dir().join(format!("tek-xcii667-{}-{}-{}", std::process::id(), tag, n));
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

fn run_emit(args: &[&std::ffi::OsStr]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_emit_x86"))
        .args(args)
        .current_dir(repo())
        .env_remove("TEKMERION_PROBLEMS")
        .output()
        .expect("run emit_x86")
}

fn describe(out: &std::process::Output) -> String {
    format!(
        "status={:?}\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn assert_shift_cancel_construction(text: &str, modulus: &str) {
    assert!(
        text.contains("let swlemma = WORD_RULE"),
        "emitted answer lacks the decoded shift-add lemma"
    );
    assert!(
        text.contains("word_add (word_shl x 32) x:int64 = word(4294967297 * val x)"),
        "emitted answer lacks the decoded shift/factor"
    );
    assert!(
        text.contains("&18446744069414584321"),
        "emitted answer lacks the decoded cancellation constant"
    );
    assert!(
        text.contains("let mmlemma_comm = prove"),
        "emitted answer lacks the commuted cancellation lemma"
    );
    assert!(
        text.contains("ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE)"),
        "emitted answer lacks the DECARRY bound close"
    );
    assert!(
        text.contains("CONJ_TAC THENL [BOUNDER_TAC[]; REAL_INTEGER_TAC]"),
        "emitted answer lacks the bound close"
    );
    assert!(
        text.contains(modulus),
        "emitted answer does not mention the parsed modulus symbol {modulus}"
    );
    assert!(
        !text.contains("mont_prodmod") && !text.contains("mont_extract"),
        "old quotient-witness scanner leaked into the shift-cancel route"
    );
}

#[test]
fn p384_targets_emit_the_decoded_shift_cancel_construction() {
    let root = repo();
    let queries = root.join("research/sealed/population2/queries");
    let objects = root.join(".bench/s2n-bignum/x86/p384");
    let p384_query = queries.join("x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt");
    let p384_object = objects.join("bignum_demont_p384.o");
    let alt_query = queries.join("x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.txt");
    let alt_object = objects.join("bignum_demont_p384_alt.o");
    if !p384_query.is_file()
        || !p384_object.is_file()
        || !alt_query.is_file()
        || !alt_object.is_file()
    {
        eprintln!(
            "skipping live p384 demont emission: benchmark inputs under {} are absent",
            root.join(".bench/s2n-bignum/x86/p384").display()
        );
        return;
    }

    let tmp = Tmp::new("p384");
    let task_out = tmp.path().join("p384.task.answer");
    let task_emitted = run_emit(&[
        OsStr::new("--task"),
        OsStr::new("x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT"),
        OsStr::new("--query"),
        p384_query.as_os_str(),
        OsStr::new("--object"),
        p384_object.as_os_str(),
        OsStr::new("--mode"),
        OsStr::new("answer"),
        OsStr::new("--out"),
        task_out.as_os_str(),
    ]);
    assert!(
        task_emitted.status.success(),
        "task-route p384 emission failed: {}",
        describe(&task_emitted)
    );
    let task_text = fs::read_to_string(&task_out).unwrap();
    assert_shift_cancel_construction(&task_text, "p_384");

    // Object-driven route (no `--task`): the object and query alone must build
    // the same construction, so no task id selects it.
    let obj_out = tmp.path().join("p384.obj.answer");
    let obj_emitted = run_emit(&[
        OsStr::new("--object"),
        p384_object.as_os_str(),
        OsStr::new("--query"),
        p384_query.as_os_str(),
        OsStr::new("--theorem"),
        OsStr::new("BIGNUM_DEMONT_P384_CORRECT"),
        OsStr::new("--op"),
        OsStr::new("demont"),
        OsStr::new("--mode"),
        OsStr::new("answer"),
        OsStr::new("--out"),
        obj_out.as_os_str(),
    ]);
    assert!(
        obj_emitted.status.success(),
        "object-driven p384 emission failed: {}",
        describe(&obj_emitted)
    );
    let obj_text = fs::read_to_string(&obj_out).unwrap();
    assert_eq!(
        task_text, obj_text,
        "task-route and object-driven p384 answers differ"
    );

    // Rename the modulus symbol in the query and theorem: the same decoded
    // construction must appear with the renamed symbol, showing no modulus
    // literal or benchmark task id is special-cased.
    let renamed_query = task_query_text(&p384_query).replace("p_384", "p_z_mod");
    let renamed_query_path = tmp.path().join("renamed.query.txt");
    fs::write(&renamed_query_path, renamed_query).unwrap();
    let renamed_out = tmp.path().join("p384.renamed.answer");
    let renamed = run_emit(&[
        OsStr::new("--object"),
        p384_object.as_os_str(),
        OsStr::new("--query"),
        renamed_query_path.as_os_str(),
        OsStr::new("--theorem"),
        OsStr::new("BIGNUM_DEMONT_RENAMED_CORRECT"),
        OsStr::new("--op"),
        OsStr::new("demont"),
        OsStr::new("--mode"),
        OsStr::new("answer"),
        OsStr::new("--out"),
        renamed_out.as_os_str(),
    ]);
    assert!(
        renamed.status.success(),
        "renamed-modulus p384 emission failed: {}",
        describe(&renamed)
    );
    let renamed_text = fs::read_to_string(&renamed_out).unwrap();
    assert_shift_cancel_construction(&renamed_text, "p_z_mod");
    assert!(
        renamed_text.contains("BIGNUM_DEMONT_RENAMED_EXEC"),
        "renamed theorem did not drive the exec constant"
    );

    // The alt object has the `mul` idiom instead of `mulx`, same decoded shape.
    let alt_out = tmp.path().join("p384_alt.answer");
    let alt = run_emit(&[
        OsStr::new("--task"),
        OsStr::new("x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT"),
        OsStr::new("--query"),
        alt_query.as_os_str(),
        OsStr::new("--object"),
        alt_object.as_os_str(),
        OsStr::new("--mode"),
        OsStr::new("answer"),
        OsStr::new("--out"),
        alt_out.as_os_str(),
    ]);
    assert!(
        alt.status.success(),
        "task-route p384_alt emission failed: {}",
        describe(&alt)
    );
    let alt_text = fs::read_to_string(&alt_out).unwrap();
    assert_shift_cancel_construction(&alt_text, "p_384");
}

fn task_query_text(path: &Path) -> String {
    fs::read_to_string(path).expect("read query")
}

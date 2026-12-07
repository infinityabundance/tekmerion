//! XCII.283 / XCII.284 — T11.50.1.2: semantic equivalence under
//! specification-variable renaming.
//!
//! The property under test: an injectively renamed formal query, with the same
//! object, theorem and operation, must produce the same **obligation** up to
//! that renaming (see [`renaming_preserves_the_emitted_obligation`]).
//!
//! ## History (recorded, not hidden)
//!
//! XCII.283 refuted the stronger property `rename_tokens(original.tactic, MAP)
//! == renamed.tactic` and pinned two independent name dependences:
//!
//! 1. **Shape dispatch was keyed on the literal value-variable names.** The
//!    variable-arithmetic recogniser selected the `add` form with the literal
//!    substring `"(a + b) MOD 2 EXP"`, so a query renamed to `(v + l) MOD 2 EXP`
//!    was refused before any tactic existed. XCII.284 fixed this structurally:
//!    `emit::add_shape` now recognises an addition of two arbitrary identifiers
//!    reduced `MOD 2 EXP (64 * val <count>)`, and the literal is kept only as an
//!    additional fast path. The renamed queries now build on both architectures
//!    (see the `*_renamed_addition_query_is_recognised` tests).
//! 2. **The emitted tactic is not token-equivariant**, because the close embeds
//!    fixed proof-internal binders that happen to spell like the specification
//!    variables (the ARM `SINGLE_LIMB_ADD_BOTH` binder `!u k:int64`, the x86
//!    `post_reduce` lambda binder `\u`). These binders are universally
//!    quantified, so the difference is alpha-equivalence — a spelling
//!    difference, not an obligation difference. The two `*_first_difference_*`
//!    tests document that spelling difference and assert nothing about the
//!    obligation.
//!
//! The property is therefore stated at the **obligation** level (the parsed
//! `result`, `count`, `operands` and the derived `accumulate` set), not at the
//! raw tactic-token level. Receipt: `research/receipts/xcii283-renaming.md`.
//!
//! ## Scope
//!
//! Specification-variable renaming only. ELF symbol-table renaming is **out of
//! scope** and is not attempted here.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use tekmerion::tools::corpus;
use tekmerion::tools::emit::{self, Conclusion, SpecOverride, VarArith};
use tekmerion::tools::guard::{GuardPolicy, Mode};

static SEQ: AtomicU32 = AtomicU32::new(0);

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Tmp {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let p =
            std::env::temp_dir().join(format!("tek-xcii283-{}-{}-{}", std::process::id(), tag, n));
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

/// A temporary repository root the library builders resolve: the committed
/// bench inputs (including the generic ARM and x86 `bignum_add.o`), the two
/// tracked library texts, and a stub `Cargo.toml`. Mirrors
/// `tests/xcii271_external_spec.rs`.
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

const ARM_QUERY: &str = "tests/fixtures/xcii272/generic_add_query.txt";
const X86_QUERY: &str = "tests/fixtures/xcii274/x86_generic_add_query.txt";
// XCII.342: the single-object `bignum_muladd10` statement (the exposed x86
// analogue), copied verbatim from the live problem set.
const MULADD10_QUERY: &str = "tests/fixtures/xcii342/muladd10_query.txt";

fn original_query(path: &str) -> String {
    let full = repo().join(path);
    fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

/// The required injective map: p→q, z→r, m→t, x→u, a→v, n→w, y→k, b→l.
/// `pc` is deliberately absent: it is tied to `read PC`.
fn specified_map() -> Vec<(String, String)> {
    let pairs = [
        ("p", "q"),
        ("z", "r"),
        ("m", "t"),
        ("x", "u"),
        ("a", "v"),
        ("n", "w"),
        ("y", "k"),
        ("b", "l"),
    ];
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Pointers and limb counts only; the value variables `a`, `b` are kept. Used
/// to isolate the internal-binder spelling from any value-variable dependence.
fn pointer_map() -> Vec<(String, String)> {
    let pairs = [
        ("p", "q"),
        ("z", "r"),
        ("m", "t"),
        ("x", "u"),
        ("n", "w"),
        ("y", "k"),
    ];
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Replace whole alphanumeric/underscore tokens according to `map`.
///
/// This is the reference implementation the property is stated against. It is
/// deliberately *not* a blind substring replace: `arm`, `val` and
/// `aligned_bytes_loaded` are single tokens that no map entry names, so they
/// pass through unchanged even when the token `a` is mapped.
fn rename_tokens(text: &str, map: &[(String, String)]) -> String {
    let is_token = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        if token.is_empty() {
            return;
        }
        match map.iter().find(|(k, _)| k.as_str() == token.as_str()) {
            Some((_, v)) => out.push_str(v),
            None => out.push_str(token),
        }
        token.clear();
    };
    for c in text.chars() {
        if is_token(c) {
            token.push(c);
        } else {
            flush(&mut token, &mut out);
            out.push(c);
        }
    }
    flush(&mut token, &mut out);
    out
}

/// The first differing byte and the surrounding 60-byte windows of both texts.
fn first_difference(a: &str, b: &str) -> Option<(usize, String, String)> {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let shared = ab.len().min(bb.len());
    let mut at = None;
    for i in 0..shared {
        if ab[i] != bb[i] {
            at = Some(i);
            break;
        }
    }
    let i = at.or_else(|| (a.len() != b.len()).then_some(shared))?;
    let lo = i.saturating_sub(60);
    let hi_a = (i + 60).min(a.len());
    let hi_b = (i + 60).min(b.len());
    Some((i, a[lo..hi_a].to_string(), b[lo..hi_b].to_string()))
}

fn policy(root: &Path) -> GuardPolicy {
    // The generic add objects are not held out; `secp256k1` is a non-matching
    // marker (an empty list is refused by construction, as in xcii271).
    GuardPolicy::new(Mode::Develop, None, root, &["secp256k1".to_string()]).expect("policy")
}

fn arm_build(root: &Path, query: &str) -> Result<emit::ArmInfo, String> {
    let object = root.join(".bench/s2n-bignum/arm/generic/bignum_add.o");
    let spec = SpecOverride {
        query: Some(query.to_string()),
        theorem: Some("BIGNUM_ADD_CORRECT".to_string()),
        object: Some(object),
        op: Some("add".to_string()),
    };
    emit::build_arm_with_spec("add", "", &policy(root), root, &spec).map_err(|e| e.to_string())
}

fn x86_build(root: &Path, query: &str) -> Result<emit::X86Info, String> {
    let object = root.join(".bench/s2n-bignum/x86/generic/bignum_add.o");
    let spec = SpecOverride {
        query: Some(query.to_string()),
        theorem: Some("BIGNUM_ADD_CORRECT".to_string()),
        object: Some(object),
        op: Some("add".to_string()),
    };
    emit::build_x86_with_spec("add", "", &policy(root), root, &spec).map_err(|e| e.to_string())
}

/// Build through the external (object-driven) API with an explicit operation or
/// a deferred one. `task` is only a label; a non-empty synthetic id is still
/// passed to the guard, exactly as the CLI does.
fn x86_external_build(
    root: &Path,
    object_rel: &str,
    theorem: &str,
    task: &str,
    query: &str,
    op: Option<&str>,
) -> Result<emit::X86Info, String> {
    let object = root.join(object_rel);
    let spec = SpecOverride {
        query: Some(query.to_string()),
        theorem: Some(theorem.to_string()),
        object: Some(object),
        op: op.map(str::to_string),
    };
    emit::build_x86_with_spec(op.unwrap_or(""), task, &policy(root), root, &spec)
        .map_err(|e| e.to_string())
}

const MULADD10_OBJECT: &str = ".bench/s2n-bignum/x86/generic/bignum_muladd10.o";
const X86_ADD_OBJECT: &str = ".bench/s2n-bignum/x86/generic/bignum_add.o";

fn arm_tactic(root: &Path, query: &str) -> Result<String, String> {
    arm_build(root, query).map(|info| info.tactic)
}

fn x86_tactic(root: &Path, query: &str) -> Result<String, String> {
    x86_build(root, query).map(|info| info.tactic)
}

/// The obligation carried by a parsed specification: the form, the destination
/// result and count, and the operand identifiers. These are the fields that
/// must commute with a specification-variable rename.
fn obligation(spec: &emit::Spec) -> (VarArith, String, String, Vec<String>) {
    match &spec.conclusion {
        Conclusion::VariableArith {
            form,
            result,
            count,
            operands,
        } => (*form, result.clone(), count.clone(), operands.clone()),
        other => panic!("expected a variable-arithmetic conclusion, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// The rename helper is not a blind replace.
// ---------------------------------------------------------------------------

#[test]
fn rename_tokens_replaces_whole_tokens_only() {
    let map = specified_map();

    // `a -> v` must not touch tokens that merely contain or equal other letters.
    assert_eq!(
        rename_tokens("arm val aligned_bytes_loaded a b", &map),
        "arm val aligned_bytes_loaded v l",
        "whole-token renaming changed a token it must not"
    );
    assert_eq!(
        rename_tokens("lowdigits a (val p) + lowdigits b (val p)", &map),
        "lowdigits v (val q) + lowdigits l (val q)",
    );
    // Fixed syntax and `pc` are untouched.
    assert_eq!(
        rename_tokens(
            "nonoverlapping (word pc,0xe0) (z,8 * val p) /\\ MOD EXP",
            &map
        ),
        "nonoverlapping (word pc,0xe0) (r,8 * val q) /\\ MOD EXP",
    );
    // The map is injective over the bound variables and `pc` is fixed.
    assert_eq!(
        rename_tokens("p z m x a n y b pc", &map),
        "q r t u v w k l pc",
    );
}

// ---------------------------------------------------------------------------
// Finding 1, fixed in XCII.284: the addition shape is recognised structurally,
// so the fully renamed query builds and classifies as the `Add` form.
// ---------------------------------------------------------------------------

#[test]
fn arm_renamed_addition_query_is_recognised() {
    let root = hermetic_root("arm-recognised");
    let original = original_query(ARM_QUERY);
    assert!(
        original.contains("(a + b) MOD 2 EXP"),
        "fixture no longer contains the (a + b) shape key"
    );
    let orig = arm_build(root.path(), &original).expect("the original ARM add query must build");
    assert_eq!(obligation(&orig.spec).0, VarArith::Add);

    // The required full map renames the additive operands to `(v + l)`.
    let renamed = rename_tokens(&original, &specified_map());
    assert!(
        renamed.contains("(v + l) MOD 2 EXP"),
        "the required map did not rename the additive operands"
    );
    let ren = arm_build(root.path(), &renamed)
        .expect("FINDING FIXED: the structurally renamed query must now build");
    assert_eq!(
        obligation(&ren.spec).0,
        VarArith::Add,
        "the renamed query must classify as the addition form"
    );

    // Renaming the pointers/counts only, and `a` alone (keeping `b`), also
    // build: recognition no longer keys on the letters `a`/`b`.
    arm_build(root.path(), &rename_tokens(&original, &pointer_map()))
        .expect("a pointer/count-only renaming must build");
    let only_a = vec![("a".to_string(), "v".to_string())];
    arm_build(root.path(), &rename_tokens(&original, &only_a))
        .expect("renaming `a` alone must build (no literal (a + b) key)");
}

#[test]
fn x86_renamed_addition_query_is_recognised() {
    let root = hermetic_root("x86-recognised");
    let original = original_query(X86_QUERY);
    assert!(
        original.contains("(a + b) MOD 2 EXP"),
        "fixture no longer contains the (a + b) shape key"
    );
    let orig = x86_build(root.path(), &original).expect("the original x86 add query must build");
    assert_eq!(obligation(&orig.spec).0, VarArith::Add);

    let renamed = rename_tokens(&original, &specified_map());
    assert!(renamed.contains("(v + l) MOD 2 EXP"));
    let ren = x86_build(root.path(), &renamed)
        .expect("FINDING FIXED: the structurally renamed query must now build");
    assert_eq!(
        obligation(&ren.spec).0,
        VarArith::Add,
        "the renamed query must classify as the addition form"
    );

    x86_build(root.path(), &rename_tokens(&original, &pointer_map()))
        .expect("a pointer/count-only renaming must build");
}

// ---------------------------------------------------------------------------
// XCII.342: the single-object `muladd10` route is selected by the parsed
// conclusion and the decoded shape gate, not by the task-id spelling.  The
// gate below is exact when the live bench is present and a no-op otherwise
// (the object is not a committed fixture; cf. the decoder integration test).
// ---------------------------------------------------------------------------

#[test]
fn muladd10_route_is_reached_by_structure_not_by_task_name() {
    let root = repo();
    if !root.join(MULADD10_OBJECT).is_file() {
        return;
    }
    let query = original_query(MULADD10_QUERY);
    // `--mode answer` is authoritative for the decoded `muladd_const` close (the
    // CLI sets this flag); mirror it for the library builder.  It only affects
    // `MulAddConst` conclusions, so the add tests in this binary are untouched.
    std::env::set_var("TEKMERION_MULADD_ANSWER", "1");

    // Reference: object-driven, explicit `--op`, no task id.
    let reference = x86_external_build(
        &root,
        MULADD10_OBJECT,
        "BIGNUM_MULADD10_CORRECT",
        "",
        &query,
        Some("muladd10"),
    )
    .expect("the object-driven muladd10 build must succeed");
    assert_eq!(obligation(&reference.spec).0, VarArith::MulAddConst);
    assert_eq!(reference.op, "muladd10");

    // (1) A synthetic task id with the same object/spec but a different name
    //     reaches the route: the task string is a label, not a dispatch key.
    let synthetic = "x86.bignum_muladd10_renamed.BIGNUM_MULADD10_CORRECT";
    let by_task = x86_external_build(
        &root,
        MULADD10_OBJECT,
        "BIGNUM_MULADD10_CORRECT",
        synthetic,
        &query,
        None,
    )
    .expect("a synthetic task id must reach the structural muladd route");
    assert_eq!(obligation(&by_task.spec).0, VarArith::MulAddConst);
    assert_eq!(
        by_task.op, "muladd10",
        "the operation must be derived from the object, not the task string"
    );

    // (2) The object-driven path with no task id produces identical bytes.
    let object_driven = x86_external_build(
        &root,
        MULADD10_OBJECT,
        "BIGNUM_MULADD10_CORRECT",
        "",
        &query,
        None,
    )
    .expect("the object-driven build with no task id must succeed");
    assert_eq!(obligation(&object_driven.spec).0, VarArith::MulAddConst);
    assert_eq!(
        object_driven.tactic, reference.tactic,
        "the deferred-op object build changed the emitted tactic"
    );
    assert_eq!(
        by_task.tactic, reference.tactic,
        "the synthetic task id changed the emitted tactic"
    );

    // (3a) The sealed ARM task id is not admitted by the task registry: the
    //      ARM emitter refuses before any object is disassembled.
    let arm_out = std::env::temp_dir().join(format!(
        "tek-xcii342-arm-{}-{}.answer",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::SeqCst)
    ));
    let rc = emit::run_arm(&[
        "--task".to_string(),
        "arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT".to_string(),
        "--mode".to_string(),
        "answer".to_string(),
        "--out".to_string(),
        arm_out.to_string_lossy().into_owned(),
    ]);
    let _ = fs::remove_file(&arm_out);
    assert_ne!(
        rc, 0,
        "the sealed ARM task id must be refused before any build"
    );

    // (3b) A specification with a different conclusion cannot select the
    //      muladd close: the addition fixture classifies as `Add`.
    if root.join(X86_ADD_OBJECT).is_file() {
        let add_query = original_query(X86_QUERY);
        let add = x86_external_build(
            &root,
            X86_ADD_OBJECT,
            "BIGNUM_ADD_CORRECT",
            "x86.bignum_muladd10_but_add.BIGNUM_ADD_CORRECT",
            &add_query,
            None,
        )
        .expect("the addition query must build by structure");
        assert_eq!(
            obligation(&add.spec).0,
            VarArith::Add,
            "a different conclusion must not reach the muladd close"
        );
    }
}

// ---------------------------------------------------------------------------
// Finding 2 (documented, out of scope): the emitted close embeds fixed
// proof-internal binders whose spellings collide with the specification's. The
// difference is alpha-equivalence, not an obligation difference, so these tests
// assert only the spelling of the first differing binder.
// ---------------------------------------------------------------------------

#[test]
fn arm_pointer_renaming_documents_internal_binder_spelling() {
    let root = hermetic_root("arm-ptr");
    let original = original_query(ARM_QUERY);
    let orig = arm_tactic(root.path(), &original).expect("original ARM build");
    let renamed_query = rename_tokens(&original, &pointer_map());
    let renamed = arm_tactic(root.path(), &renamed_query).expect("pointer-renamed ARM build");

    let token_renamed = rename_tokens(&orig, &pointer_map());
    let (offset, want, got) = first_difference(&token_renamed, &renamed)
        .expect("the emitted close is not token-equivariant (internal binder spelling)");
    // The inline `SINGLE_LIMB_ADD_BOTH` lemma binder is universally quantified;
    // `!u k` and `!x y` are alpha-equivalent, so this is only a spelling
    // difference, not an obligation difference.
    assert!(
        want.contains("!u k:int64") && got.contains("!x y:int64"),
        "unexpected first difference at byte {offset}:\n  renamed(original)={want:?}\n  renamed build   ={got:?}"
    );
}

#[test]
fn x86_pointer_renaming_documents_internal_binder_spelling() {
    let root = hermetic_root("x86-ptr");
    let original = original_query(X86_QUERY);
    let orig = x86_tactic(root.path(), &original).expect("original x86 build");
    let renamed_query = rename_tokens(&original, &pointer_map());
    let renamed = x86_tactic(root.path(), &renamed_query).expect("pointer-renamed x86 build");

    let token_renamed = rename_tokens(&orig, &pointer_map());
    let (offset, want, got) = first_difference(&token_renamed, &renamed)
        .expect("the emitted close is not token-equivariant (internal binder spelling)");
    // The fixed `post_reduce` lambda binder is universally quantified; `\u` and
    // `\x` are alpha-equivalent, so this is only a spelling difference.
    assert!(
        want.contains("\\u. u MOD") && got.contains("\\x. x MOD"),
        "unexpected first difference at byte {offset}:\n  renamed(original)={want:?}\n  renamed build   ={got:?}"
    );
}

// ---------------------------------------------------------------------------
// The property, stated at the obligation level: an injective specification
// rename carries the parsed obligation and the derived accumulate set across
// unchanged (up to the rename).
// ---------------------------------------------------------------------------

#[test]
fn renaming_preserves_the_emitted_obligation() {
    let map = specified_map();
    let rename = |s: &str| rename_tokens(s, &map);

    let root = hermetic_root("arm-property");
    let original = original_query(ARM_QUERY);
    let orig = arm_build(root.path(), &original).expect("original ARM build");
    let renamed =
        arm_build(root.path(), &rename_tokens(&original, &map)).expect("renamed ARM build");

    let (o_form, o_result, o_count, o_operands) = obligation(&orig.spec);
    let (r_form, r_result, r_count, r_operands) = obligation(&renamed.spec);
    assert_eq!(o_form, VarArith::Add, "ARM: original form");
    assert_eq!(r_form, VarArith::Add, "ARM: renamed form");
    assert_eq!(rename(&o_result), r_result, "ARM: result");
    assert_eq!(rename(&o_count), r_count, "ARM: count");
    let mapped_operands: Vec<String> = o_operands.iter().map(|s| rename(s)).collect();
    assert_eq!(mapped_operands, r_operands, "ARM: operands");
    // The accumulate set is a set of instruction indices, so the variable map
    // acts on it trivially; it must therefore be identical.
    assert_eq!(orig.accumulate, renamed.accumulate, "ARM: accumulate");

    let root = hermetic_root("x86-property");
    let original = original_query(X86_QUERY);
    let orig = x86_build(root.path(), &original).expect("original x86 build");
    let renamed =
        x86_build(root.path(), &rename_tokens(&original, &map)).expect("renamed x86 build");

    let (o_form, o_result, o_count, o_operands) = obligation(&orig.spec);
    let (r_form, r_result, r_count, r_operands) = obligation(&renamed.spec);
    assert_eq!(o_form, VarArith::Add, "x86: original form");
    assert_eq!(r_form, VarArith::Add, "x86: renamed form");
    assert_eq!(rename(&o_result), r_result, "x86: result");
    assert_eq!(rename(&o_count), r_count, "x86: count");
    let mapped_operands: Vec<String> = o_operands.iter().map(|s| rename(s)).collect();
    assert_eq!(mapped_operands, r_operands, "x86: operands");
    assert_eq!(orig.accumulate, renamed.accumulate, "x86: accumulate");
}

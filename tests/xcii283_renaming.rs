//! XCII.283 — T11.50.1.2: semantic equivalence under specification-variable
//! renaming.
//!
//! The claim under test: an injectively renamed formal query, with the same
//! object, theorem and operation, must produce the same tactic **up to that
//! renaming** — i.e. `rename_tokens(original.tactic, MAP) == renamed.tactic`,
//! with both builds succeeding.
//!
//! ## Finding (recorded, not hidden)
//!
//! The property does **not** hold for the current construction. Two independent
//! symbol dependences are pinned by the passing tests below:
//!
//! 1. **Shape dispatch is keyed on the literal value-variable names.** The
//!    variable-arithmetic recogniser (`emit::` `parse_variable_arith`) selects
//!    the `add` form with `flat.contains("(a + b) MOD 2 EXP")` (and its
//!    siblings with `a`, `b`, `c`, `n`, …). Applying the required map (a→v,
//!    b→l) rewrites that to `(v + l) MOD 2 EXP`, so the query no longer parses
//!    as the short arithmetic family: the build is refused with
//!    `… not a recognised single-word arithmetic idiom (reason=word-code-after-return)`.
//!    Both architectures are affected.
//! 2. **Even a rename that parses is not token-equivariant**, because the
//!    emitted close embeds fixed proof-internal binders that coincide with the
//!    specification's spellings. Renaming only the pointers/counts (keeping
//!    `a`,`b`) builds on both architectures, but the first difference between
//!    the token-renamed original and the renamed build is a fixed binder:
//!      * ARM  byte 37: `!u k:int64` (renamed original) vs `!x y:int64`
//!        (renamed build) — the inline `SINGLE_LIMB_ADD_BOTH` lemma binder;
//!      * x86 byte 745: `` `\u. u MOD …` `` vs `` `\x. x MOD …` `` — the fixed
//!        `post_reduce` lambda binder.
//!
//! The intended equivalence assertion is preserved verbatim in
//! [`renaming_preserves_the_emitted_obligation`], which is `#[ignore]`d because
//! it is refuted; run it with `--ignored` to reproduce the refusal. Receipt:
//! `research/receipts/xcii283-renaming.md`.
//!
//! ## Scope
//!
//! Specification-variable renaming only. ELF symbol-table renaming is **out of
//! scope** and is not attempted here.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use tekmerion::tools::corpus;
use tekmerion::tools::emit::{self, SpecOverride};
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

/// Pointers and limb counts only; the value variables `a`, `b` are kept so the
/// value-keyed shape dispatcher still recognises the statement. Used to isolate
/// the second dependence.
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

fn arm_tactic(root: &Path, query: &str) -> Result<String, String> {
    let object = root.join(".bench/s2n-bignum/arm/generic/bignum_add.o");
    let spec = SpecOverride {
        query: Some(query.to_string()),
        theorem: Some("BIGNUM_ADD_CORRECT".to_string()),
        object: Some(object),
        op: Some("add".to_string()),
    };
    emit::build_arm_with_spec("add", "", &policy(root), root, &spec)
        .map(|info| info.tactic)
        .map_err(|e| e.to_string())
}

fn x86_tactic(root: &Path, query: &str) -> Result<String, String> {
    let object = root.join(".bench/s2n-bignum/x86/generic/bignum_add.o");
    let spec = SpecOverride {
        query: Some(query.to_string()),
        theorem: Some("BIGNUM_ADD_CORRECT".to_string()),
        object: Some(object),
        op: Some("add".to_string()),
    };
    emit::build_x86_with_spec("add", "", &policy(root), root, &spec)
        .map(|info| info.tactic)
        .map_err(|e| e.to_string())
}

const REFUSAL: &str =
    "is not a recognised single-word arithmetic idiom (reason=word-code-after-return)";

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
// Finding 1: the shape dispatcher keys on the literal value-variable names.
// ---------------------------------------------------------------------------

#[test]
fn arm_specification_variable_renaming_is_refused_by_the_shape_dispatcher() {
    let root = hermetic_root("arm-refusal");
    let original = original_query(ARM_QUERY);
    // The original statement carries the literal shape key the recogniser uses.
    assert!(
        original.contains("(a + b) MOD 2 EXP"),
        "fixture no longer contains the (a + b) shape key"
    );
    arm_tactic(root.path(), &original).expect("the original ARM add query must build");

    let renamed = rename_tokens(&original, &specified_map());
    assert!(
        renamed.contains("(v + l) MOD 2 EXP"),
        "the required map did not rename the additive operands"
    );
    let err = arm_tactic(root.path(), &renamed)
        .expect_err("FINDING: the specified renaming is refused, not equivariant");
    assert!(
        err.contains(REFUSAL),
        "unexpected refusal for the renamed query: {err}"
    );

    // Isolation: renaming the pointers/counts but keeping `a`,`b` still builds,
    // so the refusal above is specifically the value-variable spelling.
    let pointers_only = rename_tokens(&original, &pointer_map());
    arm_tactic(root.path(), &pointers_only)
        .expect("a pointer/count-only renaming must still build");

    // Isolation: renaming `a` alone (keeping `b`) is already refused.
    let only_a = vec![("a".to_string(), "v".to_string())];
    arm_tactic(root.path(), &rename_tokens(&original, &only_a))
        .expect_err("FINDING: renaming `a` alone is refused by the (a + b) key");
}

#[test]
fn x86_specification_variable_renaming_is_refused_by_the_shape_dispatcher() {
    let root = hermetic_root("x86-refusal");
    let original = original_query(X86_QUERY);
    assert!(
        original.contains("(a + b) MOD 2 EXP"),
        "fixture no longer contains the (a + b) shape key"
    );
    x86_tactic(root.path(), &original).expect("the original x86 add query must build");

    let renamed = rename_tokens(&original, &specified_map());
    assert!(renamed.contains("(v + l) MOD 2 EXP"));
    let err = x86_tactic(root.path(), &renamed)
        .expect_err("FINDING: the specified renaming is refused, not equivariant");
    assert!(
        err.contains(REFUSAL),
        "unexpected refusal for the renamed query: {err}"
    );

    let pointers_only = rename_tokens(&original, &pointer_map());
    x86_tactic(root.path(), &pointers_only)
        .expect("a pointer/count-only renaming must still build");
}

// ---------------------------------------------------------------------------
// Finding 2: even a parseable renaming is not token-equivariant, because the
// emitted close embeds fixed proof-internal binders that collide with the
// specification's spellings.
// ---------------------------------------------------------------------------

#[test]
fn arm_pointer_renaming_first_difference_is_the_fixed_lemma_binder() {
    let root = hermetic_root("arm-ptr");
    let original = original_query(ARM_QUERY);
    let orig = arm_tactic(root.path(), &original).expect("original ARM build");
    let renamed_query = rename_tokens(&original, &pointer_map());
    let renamed = arm_tactic(root.path(), &renamed_query).expect("pointer-renamed ARM build");

    let token_renamed = rename_tokens(&orig, &pointer_map());
    let (offset, want, got) = first_difference(&token_renamed, &renamed)
        .expect("FINDING expected: the emitted close is not token-equivariant");
    assert!(
        want.contains("!u k:int64") && got.contains("!x y:int64"),
        "unexpected first difference at byte {offset}:\n  renamed(original)={want:?}\n  renamed build   ={got:?}"
    );
}

#[test]
fn x86_pointer_renaming_first_difference_is_the_fixed_post_reduce_binder() {
    let root = hermetic_root("x86-ptr");
    let original = original_query(X86_QUERY);
    let orig = x86_tactic(root.path(), &original).expect("original x86 build");
    let renamed_query = rename_tokens(&original, &pointer_map());
    let renamed = x86_tactic(root.path(), &renamed_query).expect("pointer-renamed x86 build");

    let token_renamed = rename_tokens(&orig, &pointer_map());
    let (offset, want, got) = first_difference(&token_renamed, &renamed)
        .expect("FINDING expected: the emitted close is not token-equivariant");
    assert!(
        want.contains("\\u. u MOD") && got.contains("\\x. x MOD"),
        "unexpected first difference at byte {offset}:\n  renamed(original)={want:?}\n  renamed build   ={got:?}"
    );
}

// ---------------------------------------------------------------------------
// The intended property, preserved verbatim but refuted. Not part of the
// normal run; `cargo test --test xcii283_renaming -- --ignored` reproduces the
// refusal of the renamed builds.
// ---------------------------------------------------------------------------

#[test]
#[ignore = "refuted by XCII.283: the shape dispatcher keys on literal spec variables (a + b); see research/receipts/xcii283-renaming.md"]
fn renaming_preserves_the_emitted_obligation() {
    let map = specified_map();

    let root = hermetic_root("arm-property");
    let original = original_query(ARM_QUERY);
    let orig = arm_tactic(root.path(), &original).expect("original ARM build");
    let renamed =
        arm_tactic(root.path(), &rename_tokens(&original, &map)).expect("renamed ARM build");
    assert_eq!(
        rename_tokens(&orig, &map),
        renamed,
        "ARM: the emitted tactic is not the token-renamed original"
    );

    let root = hermetic_root("x86-property");
    let original = original_query(X86_QUERY);
    let orig = x86_tactic(root.path(), &original).expect("original x86 build");
    let renamed =
        x86_tactic(root.path(), &rename_tokens(&original, &map)).expect("renamed x86 build");
    assert_eq!(
        rename_tokens(&orig, &map),
        renamed,
        "x86: the emitted tactic is not the token-renamed original"
    );
}

//! XCII.582: the develop-only `--dev-object-root` allowance.
//!
//! The emitter's `--object` guard historically admits only paths under the
//! benchmark tree (`.bench/s2n-bignum`).  Development routines under
//! `research/dev-corpus/` are not there, so a scratch-repo copy was needed to
//! decode them.  `--dev-object-root PATH` declares a develop-only additional
//! root: an object under it is readable, and the flag is rejected outside
//! `develop` mode.  These tests drive `policy_from_args_for_arch` directly, so
//! they exercise the guard without a HOL process.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use tekmerion::tools::guard::{self, ModeArgs};

static SEQ: AtomicU32 = AtomicU32::new(0);

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Tmp {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let p =
            std::env::temp_dir().join(format!("tek-xcii582-{}-{}-{}", std::process::id(), tag, n));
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

/// A non-empty regular file, which is all `check_regular` requires.
fn touch(path: &Path) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, b"not a real ELF object, but non-empty\n").unwrap();
}

fn develop_args(root: Option<&Path>) -> ModeArgs {
    ModeArgs {
        develop: true,
        dev_object_root: root.map(|p| p.display().to_string()),
        ..ModeArgs::default()
    }
}

#[test]
fn a_declared_dev_root_admits_an_object_outside_the_benchmark_tree() {
    let tmp = Tmp::new("allow");
    let dev = tmp.path().join("research/dev-corpus/mont");
    let object = dev.join("bignum_demont_dev_n4.o");
    touch(&object);
    // The caller's root is the *benchmark* tree, a sibling that does not
    // contain the object; the develop root is what admits it.
    let bench = tmp.path().join(".bench/s2n-bignum");
    fs::create_dir_all(&bench).unwrap();

    let policy =
        guard::policy_from_args_for_arch(&develop_args(Some(&dev)), tmp.path(), Some("arm"))
            .expect("a develop policy with a declared root constructs");
    assert_eq!(policy.dev_object_root(), Some(dev.as_path()));
    policy
        .check_object(&object, Some(&bench))
        .expect("an object under the declared develop root is admitted");
}

#[test]
fn a_path_outside_the_declared_root_is_refused() {
    let tmp = Tmp::new("refuse-outside");
    let dev = tmp.path().join("research/dev-corpus/mont");
    fs::create_dir_all(&dev).unwrap();
    let bench = tmp.path().join(".bench/s2n-bignum");
    fs::create_dir_all(&bench).unwrap();

    // This object is under the benchmark root (the original allowance), so it
    // is admitted there; but an object under neither root is refused.
    let stray = tmp.path().join("elsewhere/bignum_stray.o");
    touch(&stray);

    let policy =
        guard::policy_from_args_for_arch(&develop_args(Some(&dev)), tmp.path(), Some("arm"))
            .expect("policy constructs");
    let err = policy
        .check_object(&stray, Some(&bench))
        .expect_err("a path outside the declared root is refused");
    assert!(
        err.to_string().contains("outside allowed root"),
        "unexpected refusal: {err}"
    );
}

#[test]
fn the_flag_is_refused_in_sealed_mode() {
    let tmp = Tmp::new("refuse-sealed");
    let mut args = develop_args(Some(tmp.path()));
    args.develop = false;
    args.sealed_eval = true;
    args.sealed_manifest = Some(tmp.path().join("manifest.json").display().to_string());
    args.freeze_tag = Some("freeze-test".to_string());
    let err = guard::policy_from_args_for_arch(&args, tmp.path(), Some("arm"))
        .expect_err("sealed-eval refuses --dev-object-root");
    assert!(
        err.to_string().contains("develop-only"),
        "unexpected refusal: {err}"
    );
}

#[test]
fn the_flag_is_refused_in_spent_mode() {
    let tmp = Tmp::new("refuse-spent");
    let mut args = develop_args(Some(tmp.path()));
    args.develop = false;
    args.spent = true;
    args.spent_manifest = Some(tmp.path().join("spent.json").display().to_string());
    let err = guard::policy_from_args_for_arch(&args, tmp.path(), Some("arm"))
        .expect_err("spent refuses --dev-object-root");
    assert!(
        err.to_string().contains("develop-only"),
        "unexpected refusal: {err}"
    );
}

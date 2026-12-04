//! README release identity (T10.6.5).
//!
//! The README names the published release and links the matching crates.io
//! version.  Both must equal the `[package] version` in `Cargo.toml`.  This is
//! hermetic: it reads two committed files and touches no network.
//!
//! It fails in either direction: a stale README (version line or crates.io URL)
//! or a version bump in `Cargo.toml` not carried into the README.

use std::fs;
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The `version` under `[package]` in `Cargo.toml`, without a TOML dependency.
fn cargo_version() -> String {
    let text = fs::read_to_string(repo().join("Cargo.toml")).expect("Cargo.toml");
    let mut in_package = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_package = t == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        let Some(rest) = t.strip_prefix("version") else {
            continue;
        };
        let rest = rest.trim_start();
        if let Some(rest) = rest.strip_prefix('=') {
            let value = rest.trim().trim_matches('"').trim();
            assert!(!value.is_empty(), "empty [package] version");
            return value.to_string();
        }
    }
    panic!("no [package] version in Cargo.toml");
}

/// The version named in the README's published-release sentence.
fn readme_published_version(readme: &str) -> String {
    let line = readme
        .lines()
        .find(|l| l.contains("The published release is"))
        .expect("README must state the published release");
    let start = line
        .find('`')
        .unwrap_or_else(|| panic!("published-release line has no backticked version: {line}"))
        + 1;
    let rest = &line[start..];
    let end = rest
        .find('`')
        .unwrap_or_else(|| panic!("published-release version is not closed: {line}"));
    rest[..end].to_string()
}

/// The version in the first `crates.io/crates/tekmerion/<version>` link.
fn readme_crates_version(readme: &str) -> String {
    let marker = "crates.io/crates/tekmerion/";
    let idx = readme
        .find(marker)
        .unwrap_or_else(|| panic!("README has no versioned crates.io link ({marker})"))
        + marker.len();
    let rest = &readme[idx..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    let version = &rest[..end];
    assert!(
        !version.is_empty(),
        "README crates.io link has no version after {marker}"
    );
    version.to_string()
}

#[test]
fn readme_names_the_cargo_version_as_the_published_release() {
    let cargo = cargo_version();
    let readme = fs::read_to_string(repo().join("README.md")).expect("README.md");

    assert_eq!(
        readme_published_version(&readme),
        cargo,
        "README's published-release line must name Cargo.toml's version"
    );
    assert_eq!(
        readme_crates_version(&readme),
        cargo,
        "README's crates.io link version must equal Cargo.toml's version"
    );
    assert!(
        readme.contains(&format!("v{cargo}")),
        "README must name the published tag v{cargo}"
    );
}

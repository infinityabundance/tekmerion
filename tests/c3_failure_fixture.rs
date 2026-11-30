//! TODO C3: the published failed-trajectory fixture is content-addressed.
//!
//! `research/fixtures/c3/manifest.json` lists every journal file with the
//! sha256 of its committed bytes.  This test recomputes them, so the fixture
//! cannot drift from the digests that make it an address rather than a dump.
//!
//! The replay claim itself (every journal byte-identical to the replay run
//! after normalising `elapsed_cpu_s`) is reproduced by the command recorded in
//! the manifest; it needs a HOL Light session and is therefore not run here.

use std::fs;
use std::path::PathBuf;

use sha2::{Digest, Sha256};

fn sha256(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("research/fixtures/c3")
}

#[test]
fn c3_fixture_matches_its_manifest() {
    let dir = fixture_dir();
    let manifest = fs::read_to_string(dir.join("manifest.json")).expect("manifest.json");

    // Minimal parse: every entry is written as `{"file": "…", "sha256": "…"}`.
    let mut entries = 0usize;
    let mut rest = manifest.as_str();
    while let Some(i) = rest.find("{\"file\": \"") {
        let tail = &rest[i + "{\"file\": \"".len()..];
        let name_end = tail.find('"').expect("file name");
        let name = &tail[..name_end];
        let after = &tail[name_end..];
        let hash_start = after.find("\"sha256\": \"").expect("sha256 key") + "\"sha256\": \"".len();
        let hash_tail = &after[hash_start..];
        let hash_end = hash_tail.find('"').expect("sha256 value");
        let want = &hash_tail[..hash_end];

        let path = dir.join("journals").join(name);
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(sha256(&bytes), want, "digest drift for {name}");
        entries += 1;
        rest = &hash_tail[hash_end..];
    }

    assert_eq!(entries, 30, "the manifest must list every journal");
    assert!(
        manifest.contains("\"journal_count\": 30"),
        "journal_count must agree with the entries"
    );
}

#[test]
fn c3_failing_event_is_the_documented_one() {
    let dir = fixture_dir();
    let event = fs::read_to_string(dir.join("FAIL_TAC.event.jsonl")).expect("event file");
    assert_eq!(event.lines().count(), 1, "the fixture is one event line");
    assert!(
        event.contains("\"tactic\":\"FAIL_TAC\""),
        "the injected failure is on FAIL_TAC"
    );
    assert!(
        event.contains("G1-terminal-failure"),
        "the exception text is the documented one"
    );
    assert!(
        event.contains("\"goal_before\":"),
        "the event carries the goal it failed on"
    );
    // The line is byte-identical across the original run and its replay; the
    // manifest records why the other journals differ only in timing.
    let manifest = fs::read_to_string(dir.join("manifest.json")).expect("manifest.json");
    assert!(
        manifest.contains("elapsed_cpu_s"),
        "the manifest must state the timing field that is not reproducible"
    );
}

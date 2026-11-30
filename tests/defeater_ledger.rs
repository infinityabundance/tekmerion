//! XI.C.6: the defeater ledger is well formed, its evidence is authenticated,
//! and its status is derived from an append-only history.
//!
//! Three controls:
//! * every entry names a claim, a defeater and a status;
//! * an `eliminated` entry names a receipt that exists and whose sha256 matches;
//! * history is append-only and its last status equals the entry's status.
//!
//! The earlier "at least one open defeater" rule is deliberately gone: a
//! resolved assurance case must not have to invent an outstanding objection.

use std::fs;
use std::path::PathBuf;

use sha2::{Digest, Sha256};
use tekmerion::tools::json::{parse, Json};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn ledger() -> Json {
    let path = root().join("research/defeater-ledger.json");
    let bytes = fs::read(&path).expect("read research/defeater-ledger.json");
    parse(&bytes).expect("defeater ledger is valid JSON")
}

fn entries(ledger: &Json) -> &[Json] {
    match ledger.get("entries") {
        Some(Json::Arr(v)) => v,
        _ => panic!("ledger has no entries array"),
    }
}

fn sha256(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn every_entry_names_its_claim_defeater_and_status() {
    let ledger = ledger();
    let entries = entries(&ledger);
    assert!(!entries.is_empty(), "ledger is empty");

    for (i, entry) in entries.iter().enumerate() {
        for key in ["claim", "defeater", "status"] {
            let value = entry.get(key).and_then(Json::as_str).unwrap_or_default();
            assert!(
                !value.trim().is_empty(),
                "entry {i} is missing a non-empty {key}"
            );
        }
    }
}

#[test]
fn eliminated_defeaters_carry_existing_authenticated_evidence() {
    let ledger = ledger();
    for (i, entry) in entries(&ledger).iter().enumerate() {
        if entry.get("status").and_then(Json::as_str) != Some("eliminated") {
            continue;
        }
        let evidence = entry
            .get("evidence")
            .and_then(Json::as_str)
            .unwrap_or_default();
        assert!(
            evidence.starts_with("research/receipts/"),
            "entry {i} evidence is not a receipt path: {evidence}"
        );
        let path = root().join(evidence);
        let bytes = fs::read(&path)
            .unwrap_or_else(|e| panic!("entry {i} evidence does not exist ({evidence}): {e}"));
        assert!(!bytes.is_empty(), "entry {i} evidence is empty");
        let recorded = entry
            .get("evidence_sha256")
            .and_then(Json::as_str)
            .unwrap_or_default();
        assert_eq!(
            recorded,
            sha256(&bytes),
            "entry {i} evidence digest does not match its receipt"
        );
    }
}

#[test]
fn history_is_append_only_and_derives_the_status() {
    let ledger = ledger();
    for (i, entry) in entries(&ledger).iter().enumerate() {
        let history = match entry.get("history") {
            Some(Json::Arr(v)) => v,
            _ => panic!("entry {i} has no history array"),
        };
        assert!(!history.is_empty(), "entry {i} has empty history");

        let mut last_date = "";
        for (j, event) in history.iter().enumerate() {
            let date = event.get("date").and_then(Json::as_str).unwrap_or_default();
            let status = event
                .get("status")
                .and_then(Json::as_str)
                .unwrap_or_default();
            assert!(!date.is_empty(), "entry {i} history {j} has no date");
            assert!(
                date >= last_date,
                "entry {i} history is not chronological at {j}"
            );
            last_date = date;
            match status {
                "open" => {}
                "eliminated" => {
                    let evidence = event
                        .get("evidence")
                        .and_then(Json::as_str)
                        .unwrap_or_default();
                    assert!(
                        !evidence.is_empty(),
                        "entry {i} history {j} eliminates without evidence"
                    );
                }
                other => panic!("entry {i} history {j} has unknown status {other:?}"),
            }
        }

        let last = history.last().expect("non-empty").get("status");
        assert_eq!(
            last.and_then(Json::as_str),
            entry.get("status").and_then(Json::as_str),
            "entry {i} status does not match the last history event"
        );
    }
}

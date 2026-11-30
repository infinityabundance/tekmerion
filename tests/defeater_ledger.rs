//! XI.C.6: the defeater ledger is well formed and cannot be laundered.
//!
//! Every assurance claim in `research/defeater-ledger.json` must carry its
//! strongest unrefuted defeater. An `eliminated` defeater must name the receipt
//! that eliminates it. The ledger must retain at least one open defeater: an
//! assurance case with nothing open is not credible, it is empty.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::json::{parse, Json};

fn ledger() -> Json {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("research/defeater-ledger.json");
    let bytes = fs::read(&path).expect("read research/defeater-ledger.json");
    parse(&bytes).expect("defeater ledger is valid JSON")
}

#[test]
fn every_entry_names_its_claim_defeater_and_status() {
    let ledger = ledger();
    let entries = match ledger.get("entries") {
        Some(Json::Arr(v)) => v,
        _ => panic!("ledger has no entries array"),
    };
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
fn eliminated_defeaters_name_their_evidence() {
    let ledger = ledger();
    let entries = match ledger.get("entries") {
        Some(Json::Arr(v)) => v,
        _ => panic!("ledger has no entries array"),
    };
    for (i, entry) in entries.iter().enumerate() {
        let status = entry
            .get("status")
            .and_then(Json::as_str)
            .unwrap_or_default();
        match status {
            "open" => {}
            "eliminated" => {
                let evidence = entry
                    .get("evidence")
                    .and_then(Json::as_str)
                    .unwrap_or_default();
                assert!(
                    !evidence.trim().is_empty(),
                    "entry {i} is eliminated without evidence"
                );
                assert!(
                    evidence.starts_with("research/receipts/"),
                    "entry {i} evidence is not a receipt path: {evidence}"
                );
            }
            other => panic!("entry {i} has an unknown status {other:?}"),
        }
    }
}

#[test]
fn the_ledger_is_not_laundered_to_empty() {
    let ledger = ledger();
    let entries = match ledger.get("entries") {
        Some(Json::Arr(v)) => v,
        _ => panic!("ledger has no entries array"),
    };
    let open = entries
        .iter()
        .filter(|e| e.get("status").and_then(Json::as_str) == Some("open"))
        .count();
    assert!(
        open >= 1,
        "a ledger with no open defeater is not credible: it would mean every assurance claim is closed"
    );
}

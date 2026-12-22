//! Integration tests for the `todo_inventory` library and CLI.
//!
//! The inventory must see every checklist marker (`[ ]`, `[x]`, `[X]`, `[~]`,
//! `[!]`), give every box a stable identity, and never upgrade a tick to a
//! satisfied state. The last test runs against the repository's real `TODO.md`.

use std::path::PathBuf;

use tekmerion::tools::todo_inventory::{
    dispositions_from_triage, inventory, triage, validate_dispositions, DispositionRecord,
    Inventory,
};

/// The completion words a disposition may never carry.
const COMPLETION_WORDS: &[&str] = &["SATISFIED", "DONE", "COMPLETE", "FIXED"];

fn real_inventory() -> Inventory {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("TODO.md");
    let text = std::fs::read_to_string(&path).expect("read the repository TODO.md");
    inventory(&text)
}

const ALL_KINDS: &str = "\
- [ ] an open box
- [x] a ticked box
- [X] another ticked box
- [~] a partial box
- [!] a blocked box
";

fn count(inventory: &tekmerion::tools::todo_inventory::Inventory, kind: &str) -> usize {
    *inventory.counts.get(kind).unwrap_or(&0)
}

#[test]
fn all_marker_kinds_are_recognised() {
    let inventory = inventory(ALL_KINDS);
    assert_eq!(inventory.total, 5);
    assert_eq!(count(&inventory, "OPEN"), 1);
    assert_eq!(count(&inventory, "TICKED"), 2);
    assert_eq!(count(&inventory, "PARTIAL"), 1);
    assert_eq!(count(&inventory, "BLOCKED"), 1);
}

#[test]
fn a_ticked_box_is_never_satisfied() {
    let inventory = inventory(ALL_KINDS);
    for item in &inventory.items {
        if item.kind == "TICKED" {
            assert_eq!(
                item.disposition, "TICKED_UNVERIFIED",
                "a tick is not proof: {item:?}"
            );
        }
    }
    assert!(
        inventory
            .items
            .iter()
            .all(|item| item.disposition != "SATISFIED"),
        "the inventory must never emit SATISFIED"
    );
}

#[test]
fn partly_fixed_tick_is_a_contradiction() {
    let inventory = inventory("- [x] XYZ.1 partly fixed\n");
    assert_eq!(inventory.total, 1);
    assert_eq!(count(&inventory, "TICKED"), 1);
    assert_eq!(inventory.contradictions, 1);
    let item = &inventory.items[0];
    assert_eq!(item.id, "XYZ.1");
    assert_eq!(item.disposition, "TICKED_UNVERIFIED");
    assert!(
        item.contradiction,
        "a tick beside 'partly' contradicts itself"
    );
}

#[test]
fn anonymous_id_is_stable_under_relocation() {
    let first = inventory("  - [ ] do the thing\n");
    let first_id = first.items[0].id.clone();
    assert!(first_id.starts_with("ANON-"), "expected an anonymous id");

    let relocating = inventory("intro line\n## heading\n  - [ ] do the thing\n");
    assert_eq!(relocating.items.len(), 1);
    let moved_id = relocating.items[0].id.clone();
    assert_eq!(
        first_id, moved_id,
        "moving the same text to a new line must not change its identity"
    );
}

#[test]
fn explicit_identifier_is_used_when_present() {
    let inventory = inventory("- [~] ALE.01 something\n");
    let item = &inventory.items[0];
    assert_eq!(item.id, "ALE.01");
    assert_eq!(item.kind, "PARTIAL");
    assert_eq!(item.disposition, "PARTIAL");
    assert!(!item.contradiction);
}

#[test]
fn anonymous_collisions_are_disambiguated_deterministically() {
    let text = "- [ ] duplicate box\n- [ ] duplicate box\n";
    let first_run = inventory(text);
    let second_run = inventory(text);

    assert_eq!(first_run.items.len(), 2);
    assert_ne!(
        first_run.items[0].id, first_run.items[1].id,
        "identical anonymous texts must get distinct ids"
    );
    assert_eq!(first_run.items[0].id, second_run.items[0].id);
    assert_eq!(first_run.items[1].id, second_run.items[1].id);
    assert!(first_run.items[1].id.ends_with("-2"));
}

#[test]
fn real_todo_inventory_is_self_consistent() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // The active root TODO.md after the T11.125.7 split.
    let active_path = root.join("TODO.md");
    let active_text = std::fs::read_to_string(&active_path).expect("read the repository TODO.md");
    let active = inventory(&active_text);
    assert_eq!(
        active.total,
        active.items.len(),
        "total must equal the item count"
    );
    assert!(
        active.total > 0,
        "the active TODO.md must contain checklist boxes"
    );
    assert!(
        count(&active, "PARTIAL") >= 1,
        "the active TODO.md must expose its partial boxes"
    );
    assert!(
        active
            .items
            .iter()
            .all(|item| item.disposition != "SATISFIED"),
        "no item may be reported SATISFIED"
    );
    // The historical >1000-box queue now lives in the split legacy file; the
    // original large-file assertions apply there.
    let legacy_path = root.join("research/todo-open/legacy-pre-t11.md");
    let legacy_text =
        std::fs::read_to_string(&legacy_path).expect("read the historical legacy TODO queue");
    let legacy = inventory(&legacy_text);
    assert_eq!(
        legacy.total,
        legacy.items.len(),
        "total must equal the item count"
    );
    assert!(
        legacy.total > 1000,
        "the historical legacy TODO queue has well over 1000 boxes, got {}",
        legacy.total
    );
    assert!(
        count(&legacy, "PARTIAL") >= 1,
        "the historical [~] items (ALE.01/ALE.04) must be seen"
    );
    assert!(
        legacy
            .items
            .iter()
            .any(|item| item.id.starts_with("ALE.01")),
        "the historical [~] ALE.01 item must be seen"
    );
    assert!(
        legacy
            .items
            .iter()
            .any(|item| item.id.starts_with("ALE.04")),
        "the historical [~] ALE.04 item must be seen"
    );
    assert!(
        legacy
            .items
            .iter()
            .all(|item| item.disposition != "SATISFIED"),
        "no item may be reported SATISFIED"
    );
}

const MIXED_KINDS: &str = "\
- [ ] an open box\n\
- [x] a plain ticked box\n\
- [x] MIX.1 partly fixed\n\
- [~] MIX.2 only some of it\n\
- [!] MIX.3 blocked on a credential\n";

#[test]
fn triage_selects_partial_blocked_and_contradiction_only() {
    let inventory = inventory(MIXED_KINDS);
    let triaged = triage(&inventory);

    let ids: Vec<&str> = triaged.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, vec!["MIX.1", "MIX.2", "MIX.3"]);

    let reasons: Vec<&str> = triaged.iter().map(|item| item.reason.as_str()).collect();
    assert_eq!(
        reasons,
        vec!["TICKED_CONTRADICTION", "PARTIAL", "BLOCKED"],
        "only the partial, blocked and contradicting-tick boxes are selected"
    );
    assert!(
        triaged.iter().all(|item| item.reason != "OPEN"),
        "open boxes belong to the original audit, not the triage ledger"
    );
    assert_eq!(
        triaged
            .iter()
            .filter(|item| item.reason == "TICKED_CONTRADICTION")
            .count(),
        1,
        "the plain ticked box must not be selected"
    );
}

#[test]
fn triage_count_matches_inventory_on_real_todo() {
    let inventory = real_inventory();
    let triaged = triage(&inventory);

    let expected =
        count(&inventory, "PARTIAL") + count(&inventory, "BLOCKED") + inventory.contradictions;
    assert_eq!(
        triaged.len(),
        expected,
        "triage must select exactly PARTIAL + BLOCKED + contradictions"
    );
    assert!(!triaged.is_empty(), "the real TODO.md has a triage backlog");
}

#[test]
fn dispositions_never_assert_completion() {
    let inventory = real_inventory();
    let dispositions = dispositions_from_triage(&triage(&inventory));
    assert!(!dispositions.items.is_empty());

    for record in &dispositions.items {
        assert_eq!(record.state, "AWAITING_REVIEW", "{record:?}");
        assert!(
            !COMPLETION_WORDS.contains(&record.state.as_str()),
            "a disposition may never assert completion: {record:?}"
        );
    }
}

#[test]
fn dispositions_validate_on_real_todo() {
    let inventory = real_inventory();
    let dispositions = dispositions_from_triage(&triage(&inventory));
    assert!(
        validate_dispositions(&dispositions, &inventory).is_ok(),
        "a freshly built ledger must validate"
    );
}

#[test]
fn dispositions_reject_extra_or_missing_ids() {
    let inventory = real_inventory();
    let dispositions = dispositions_from_triage(&triage(&inventory));

    let mut dropped = dispositions.clone();
    dropped.items.remove(0);
    assert!(
        validate_dispositions(&dropped, &inventory).is_err(),
        "a ledger missing an id must be refused"
    );

    let mut extra = dispositions.clone();
    extra.items.push(DispositionRecord {
        id: "EXTRA.999".to_string(),
        reason: "PARTIAL".to_string(),
        state: "AWAITING_REVIEW".to_string(),
        required_evidence: String::new(),
        note: String::new(),
    });
    assert!(
        validate_dispositions(&extra, &inventory).is_err(),
        "a ledger with an unknown id must be refused"
    );
}

#[test]
fn triage_is_deterministic_and_line_ordered() {
    let inventory = real_inventory();
    let first = triage(&inventory);
    let second = triage(&inventory);
    assert_eq!(first, second, "triage must be deterministic");
    assert!(
        first.windows(2).all(|pair| pair[0].line <= pair[1].line),
        "triage must be ordered by line"
    );
}

#[test]
fn detail_captures_the_full_continuation_block() {
    // A box's true requirement is not its first physical line: nested
    // requirements, wrapped prose and amendments follow on indented lines. The
    // inventory must keep them in `detail` while `text` stays the first line.
    let text = "\
- [~] **X.1. Do the thing.** first line
  continuation one: a nested requirement
  - [ ] a nested sub-box that is also its own item
  continuation two: Acceptance: conditions.

- [ ] Y.2 a sibling box
";
    let inventory = inventory(text);
    let x1 = inventory
        .items
        .iter()
        .find(|item| item.id == "X.1")
        .expect("X.1 is present");
    assert_eq!(
        x1.text, "**X.1. Do the thing.** first line",
        "text is the first line only"
    );
    assert!(x1.detail.starts_with(&x1.text), "detail extends text");
    assert!(
        x1.detail.contains("continuation one"),
        "detail keeps continuations"
    );
    assert!(
        x1.detail.contains("Acceptance: conditions."),
        "detail reaches the end of the block"
    );
    assert!(
        x1.detail.contains("a nested sub-box"),
        "detail keeps nested sub-boxes"
    );
    assert!(
        !x1.detail.contains("a sibling box"),
        "a sibling at the same indent is not absorbed"
    );
    assert!(
        inventory.items.iter().any(|item| item.id != "X.1"
            && item
                .text
                .contains("a nested sub-box that is also its own item")),
        "the nested sub-box is also its own item"
    );
}

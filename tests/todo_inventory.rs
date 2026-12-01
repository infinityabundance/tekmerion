//! Integration tests for the `todo_inventory` library and CLI.
//!
//! The inventory must see every checklist marker (`[ ]`, `[x]`, `[X]`, `[~]`,
//! `[!]`), give every box a stable identity, and never upgrade a tick to a
//! satisfied state. The last test runs against the repository's real `TODO.md`.

use std::path::PathBuf;

use tekmerion::tools::todo_inventory::inventory;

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
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("TODO.md");
    let text = std::fs::read_to_string(&path).expect("read the repository TODO.md");
    let inventory = inventory(&text);

    assert_eq!(
        inventory.total,
        inventory.items.len(),
        "total must equal the item count"
    );
    assert!(
        inventory.total > 1000,
        "the historical TODO.md has well over 1000 boxes, got {}",
        inventory.total
    );
    assert!(
        count(&inventory, "PARTIAL") >= 1,
        "the historical [~] items (ALE.01/ALE.04) must be seen"
    );
    assert!(
        inventory
            .items
            .iter()
            .all(|item| item.disposition != "SATISFIED"),
        "no item may be reported SATISFIED"
    );
}

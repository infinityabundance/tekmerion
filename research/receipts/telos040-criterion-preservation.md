# TELOS.040 — acceptance-criterion preservation (P0) + identity semantics

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Defect (P0, external review):** the historical inventory captured only the
  **first physical line** of each checklist box, so imported acceptance criteria
  were truncated. Example: `ALE.01` was imported as
  `**ALE.01. Prove the production encoder's representation correspondence.** Model`
  — dropping the numbering bijection, clause order, polarity, validator
  soundness and the explicit `Acceptance:` conditions. An obligation could then be
  discharged against a materially weaker criterion than originally established.

## Fix

1. **Inventory captures the full semantic block.** `src/tools/todo_inventory.rs`
   gains `BoxItem::detail` = the box body plus **every following line indented
   strictly deeper than the box** (wrapped prose, nested sub-bullets, amendments,
   nested requirements), ending at the next line at or above the box's indent (so
   sibling boxes are never absorbed). `text` remains the first line, so the stable
   identity (`[A-Z]...` id or `ANON-<sha>`) is unchanged.
2. **Importer uses the full block and content-binds it.**
   `src/obligations.rs`: `import_candidates` sets `acceptance = detail` (fallback
   `text` for pre-detail inventories) and `acceptance_digest = sha256(normalise(acceptance))`
   (64-hex, validated on load). The criterion is now bound to its exact content, so
   a silent edit is detectable.
3. **Identity semantics (no silent overwrite).** `import_inventory` now
   distinguishes: identical re-import → no-op; a **richer capture of the same
   stable id** (new acceptance is an extension of the stored one) → refined in
   place, counted as `updated`; a **genuinely changed criterion** (not an
   extension) → `Err` revision conflict naming the id. A non-`AWAITING_REVIEW`
   id is still refused (unchanged).
4. **Atomic replacement.** The CLI writes the canonical registry via a sibling
   temp file + `rename` (`write_atomic`), so an interrupted write cannot leave a
   truncated ledger.

## Regeneration (measured)

```
todo_inventory --input TODO.md --out research/historical-inventory.json
  INVENTORY total=1538 OPEN=861 TICKED=502 PARTIAL=79 BLOCKED=96 contradictions=14
obligations --registry research/obligations.json \
            --import-inventory research/historical-inventory.json \
            --out research/obligations.json
  IMPORT_OK added=0 updated=189 total=232
obligations --check --strict
  CHECK_OK
```

`ALE.01` after regeneration: acceptance length **1693** (contains `numbering
bijection` and `Acceptance:`), `acceptance_digest =
84d5b99387a4092d81b0e612b8601cf23576d79a5d0910c214b223d85c1c1e3e`, state still
`AWAITING_REVIEW`. (The 1536 → 1538 total is the two `- [ ]` boxes added this
session; counts of `PARTIAL`/`BLOCKED`/contradictions are unchanged.)

## Tests

`tests/todo_inventory.rs`: `detail_captures_the_full_continuation_block`.
`tests/obligations.rs`: `import_uses_the_full_criterion_not_the_first_line`,
`import_refines_a_richer_capture_in_place`, `import_refuses_a_conflicting_criterion`,
`seed_registry_criteria_are_not_truncated` (loads the real `research/obligations.json`
and asserts `ALE.01` is the full block with a 64-hex digest).

```
cargo test --test obligations   -> 68 passed
cargo test --test todo_inventory -> 14 passed
cargo test --test tools_emit     -> 14 passed (answers byte-identical)
cargo test --test axis_a_ledger  -> 3 passed
cargo clippy --all-targets -D warnings, cargo fmt --check -> clean
```

## Boundaries (recorded)

- The 43 hand-authored `TELOS.*` seeds keep `acceptance_digest = null`; the fix
  targets the **imported historical** criteria (the 189 `AWAITING_REVIEW`).
- Source-revision binding = the registry's own git commit plus the per-criterion
  `acceptance_digest`; the importer does not shell out to git for a per-file SHA.
- The **semantic dependency graph** is still incomplete: the 43 `TELOS.*` carry
  edges, but the 189 imported `AWAITING_REVIEW` obligations have none yet — that,
  and adjudicating them, is the next crosswalk step.
- This does not change coverage (55/898) or cost; it closes the requirement-loss
  path the review raised.

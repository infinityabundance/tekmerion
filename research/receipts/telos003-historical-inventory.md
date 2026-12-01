# TELOS.003 / TELOS.035 — full checklist inventory (all marker kinds)

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Advances:** TELOS.003 (inventory the entire programme), TELOS.035 (audit all history),
  TELOS.005 (a tick is not completion), TELOS.002 (identity survives relocation).
- **Status:** the inventory foundation is built and green. Full disposition reconciliation remains
  open (see Scope).

## Why this matters (the review's exact complaint)

The existing `todo_triage` only scans lines beginning `- [ ]`. The full inventory shows what that
misses.

## What was built

- `src/tools/todo_inventory.rs` — recognises **every** checklist marker:
  `- [ ]` OPEN, `- [x]`/`- [X]` TICKED, `- [~]` PARTIAL, `- [!]` BLOCKED.
- `src/bin/todo_inventory.rs` — `todo_inventory [--input <path>] [--out <path>] [--json]`.
- `tests/todo_inventory.rs` — 7 controls.
- `research/historical-inventory.json` — the generated deliverable (one record per box).

### Stable identity (TELOS.002)

A box's id is the first explicit identifier token (`XCII.1a`, `ALE.S3`, `RV.54`, `TELOS.008`, …) if
present; otherwise `ANON-<sha256(normalised text)[0..16]>`, with deterministic collision suffixes.
Identity is the *text*, not the line number, so relocation/reindentation does not change it (control:
`anonymous_id_is_stable_under_relocation`).

### Candidate dispositions only — never completion (TELOS.005)

`OPEN`→`OPEN`, `TICKED`→`TICKED_UNVERIFIED`, `PARTIAL`→`PARTIAL`, `BLOCKED`→`BLOCKED`. The tool
**never emits `SATISFIED`** for any input. A tick is not proof; a ticked box whose text contains
"partly/partial/not done/not yet/open/todo/remains" is flagged `contradiction` — the review's
"partly fixed" false-closure hazard, mechanised.

## Measured result (verbatim CLI output)

```
$ cargo run --offline -q --bin todo_inventory -- --input TODO.md
INVENTORY total=1536 OPEN=859 TICKED=502 PARTIAL=79 BLOCKED=96 contradictions=14
```

`research/historical-inventory.json` is internally consistent (`total == len(items) == 1536`) and
contains **0** `SATISFIED` dispositions (verified by loading the JSON).

### What the `- [ ]`-only classifier could not see

- **79 `[~]` PARTIAL** and **96 `[!]` BLOCKED** items — invisible to the old tool, and exactly the
  composite/partial/blocked work the review said was unaccounted for.
- **14 `contradictions`** — ticked boxes whose own prose says they are not finished.

## Commands (re-run by the orchestrator, verbatim)

```
$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ...            # clean

$ cargo test --offline --test todo_inventory
running 7 tests
test result: ok. 7 passed; 0 failed

$ cargo run --offline -q --bin todo_inventory -- --input TODO.md
INVENTORY total=1536 OPEN=859 TICKED=502 PARTIAL=79 BLOCKED=96 contradictions=14

$ tools/cap.sh 12G -- cargo test --offline --all-targets
  <all suites: test result: ok, 0 failed>   (todo_triage, obligations 25, episteme_import 18 intact)
```

Controls: `all_marker_kinds_are_recognised`, `a_ticked_box_is_never_satisfied`,
`partly_fixed_tick_is_a_contradiction`, `anonymous_id_is_stable_under_relocation`,
`explicit_identifier_is_used_when_present`,
`anonymous_collisions_are_disambiguated_deterministically`,
`real_todo_inventory_is_self_consistent`.

## Scope — what this does and does not close

- **Done:** a complete, deterministic, relocation-stable inventory of all 1,536 boxes with
  marker-derived candidate dispositions and contradiction flags; a generated artefact; controls.
  This is the *inventory* the review asked for.
- **Not done (open):** this is a discovery aid, not closure authority. Assigning each item a
  justified final disposition — `VERIFIED_COMPLETE` / `SUPERSEDED_BY_VERIFIED_COMPLETE` /
  `ALTERNATIVE_SATISFIED` / `NON_ACTIONABLE_NOTE` / `OPEN` / `PARTIAL` / `BLOCKED` — with evidence,
  and adjudicating the **14 contradictions** and the **79 partial / 96 blocked** items against their
  original acceptance criteria (TELOS.035 dispositions, TELOS.007 stale reconciliation, TELOS.040
  crosswalk), remains to be done. The inventory is the input to that work, not its conclusion.
- No coverage change: still 48/898.

# TELOS.040 — crosswalk: the 189-item backlog folded into the canonical registry

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Addresses the review's architectural point** ("reuse Tekmerion's existing evidence infrastructure
  … rather than build another disconnected evidence system"; one truth system, not two).
- **Status:** implemented and green; this is the merge/crosswalk foundation, not the per-item
  adjudication (see Scope).

## What changed

- **New explicit state `AWAITING_REVIEW`** in the canonical registry. It is *not* completion, *not*
  a claim, *not* closed, and never discharges a dependency. It **is** counted as actionable.
- **Import command** `obligations --registry <r> --out <o> --import-inventory <inventory>`:
  selects exactly the previously-invisible items (`kind==PARTIAL`, `kind==BLOCKED`, or
  `kind==TICKED && contradiction`), and appends each as an `AWAITING_REVIEW` obligation carrying:
  `origin = TODO.md#L<line>`, `acceptance = <box text>`, `residual_assumptions =
  ["marker-derived from a TODO checkbox; not evidence-adjudicated"]`, `defeaters = ["triage: <reason>"]`.
  It **refuses** duplicate ids (against the registry or within the selection) and is **idempotent**.
- **Merged data:** `research/obligations.json` now holds **232** obligations — the 43 TELOS entries
  unchanged plus **189 `AWAITING_REVIEW`** (79 PARTIAL + 96 BLOCKED + 14 contradiction). The separate
  `research/dispositions.json` becomes the *input* to this merge, not a rival store.

## Measured result (orchestrator re-ran, verbatim)

```
$ cargo run --offline -q --bin obligations -- --registry research/obligations.json \
      --out research/obligations.json --import-inventory research/historical-inventory.json
IMPORT_OK added=0 total=232          (idempotent: the merge already happened)

$ python3 - (count obligations.json)
total 232   {'AWAITING_REVIEW': 189, 'OPEN': 41, 'SATISFIED': 2}

$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --check
CHECK_OK
$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --verify
VERIFY_OK
$ cargo test --offline --test obligations     # 45 passed
$ tools/cap.sh 12G -- cargo test --offline --all-targets
  <all suites: test result: ok, 0 failed>
```

New controls: `awaiting_review_is_actionable_but_never_satisfied`,
`import_selects_only_partial_blocked_and_contradiction`, `import_refuses_duplicate_id`,
`import_is_idempotent`, `merged_seed_has_the_full_backlog`.

Dashboard now reports `STATE AWAITING_REVIEW 189`, `ACTIONABLE 230` — the real backlog, in one store.

## Honest scope

- The 189 are **marker-derived** (`AWAITING_REVIEW`), not adjudicated. Promoting any to
  `VERIFIED_COMPLETE` requires its decisive command and evidence (TELOS.035). None is claimed.
- This merges the *discovery* backlog into the canonical store so there is one derived view; it does
  not yet fold historical ids into the TELOS dependency graph, nor wire the store into
  Episteme/lifecycle (TELOS.015).
- No coverage change: still 48/898.

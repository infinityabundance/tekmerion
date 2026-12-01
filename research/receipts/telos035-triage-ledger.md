# TELOS.035 / TELOS.036 — triage ledger of the previously-invisible backlog

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Advances:** TELOS.035 (audit all history), TELOS.003, TELOS.036 (obligation calculus input),
  TELOS.005 (no completion-by-marker).
- **Status:** the 189 hidden items are now enumerated, stable-ID'd and queued `AWAITING_REVIEW`.
  Actual evidence-based disposition remains open (see Scope).

## What this does

The full inventory (TELOS.003) showed the `- [ ]`-only audit missed **79 `[~]` partial**, **96
`[!]` blocked**, and **14 self-contradicting ticked** items. This turn turns those **189** items into
a machine-readable triage ledger, each with a stable id and an explicit `AWAITING_REVIEW` state —
never a completion word.

### Library/CLI (extends `todo_inventory`)

- `triage(&Inventory) -> Vec<TriageItem>` selects exactly: `PARTIAL`, `BLOCKED`, and `TICKED` with
  `contradiction == true`, ordered by line then id.
- `dispositions_from_triage(&[TriageItem]) -> Dispositions`; every record is
  `state = AWAITING_REVIEW`, `required_evidence`/`note` empty.
- `validate_dispositions(&Dispositions, &Inventory) -> Result<(), String>` refuses: missing/extra
  ids vs the triage set, duplicate ids, and any completion-like state
  (`SATISFIED`/`DONE`/`COMPLETE`/`FIXED`).
- CLI `--triage` prints `TRIAGE total=… PARTIAL=… BLOCKED=… TICKED_CONTRADICTION=…`;
  `--triage-out <path>` validates then writes the ledger (`TRIAGE_INVALID <reason>` on failure).

## Measured result (verbatim)

```
$ cargo run --offline -q --bin todo_inventory -- --input TODO.md --triage
TRIAGE total=189 PARTIAL=79 BLOCKED=96 TICKED_CONTRADICTION=14
```

`research/dispositions.json`: **189 records**, all `AWAITING_REVIEW`;
reasons `{BLOCKED: 96, PARTIAL: 79, TICKED_CONTRADICTION: 14}`; **0** completion words.

## Commands (re-run by the orchestrator, verbatim)

```
$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ...            # clean

$ cargo test --offline --test todo_inventory
running 13 tests
test result: ok. 13 passed; 0 failed

$ python3 - (count dispositions.json)
records 189 ; states {AWAITING_REVIEW: 189} ;
reasons {BLOCKED:96, PARTIAL:79, TICKED_CONTRADICTION:14} ; completion_words 0

$ tools/cap.sh 12G -- cargo test --offline --all-targets
  <all suites: test result: ok, 0 failed>   (todo_triage 1, obligations 25, episteme_import 18 intact)
```

New controls: `triage_selects_partial_blocked_and_contradiction_only`,
`triage_count_matches_inventory_on_real_todo`, `dispositions_never_assert_completion`,
`dispositions_validate_on_real_todo`, `dispositions_reject_extra_or_missing_ids`,
`triage_is_deterministic_and_line_ordered`.

## Scope — what remains open

- This is the **queue**, not the verdict. Each of the 189 items still needs a justified disposition
  (`VERIFIED_COMPLETE` / `SUPERSEDED_BY_VERIFIED_COMPLETE` / `ALTERNATIVE_SATISFIED` /
  `NON_ACTIONABLE_NOTE` / `OPEN` / `PARTIAL` / `BLOCKED`) backed by evidence and the decisive
  command, then folded into `research/obligations.json` (TELOS.035/.036). The 14 contradictions are
  the highest-priority adjudications (a ticked box that says it is not finished).
- The ledger is not yet reconciled with the TELOS registry; it lives beside it until the crosswalk
  (TELOS.040) merges historical ids into the canonical graph.
- No coverage change: still 48/898.

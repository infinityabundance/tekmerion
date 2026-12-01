# TELOS.008 / TELOS.005 — refuse a SATISFIED closure that betrays unfinished work

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Advances:** TELOS.008 (adversarial robustness: "partial evidence presented as complete",
  "future-tense promise presented as execution"), TELOS.005 (no completion by words).
- **Status:** implemented and green; TELOS.008 remains open for its other cases (see Scope).

## Rules added (load-time, SATISFIED only)

1. A `SATISFIED` obligation's `closure` must have non-empty `decision`, `revision`, and
   `justification` (`TELOS.008 closure`).
2. The `closure.justification` must not contain an unfinished-work marker — `will `, `next `,
   `pending`, `not yet`, `not done`, `todo`, `to do`, `partial`, `partly`, `incomplete`,
   `remaining`, `still open`, `should be` (`TELOS.008 unfinished-closure`). A closure that says it
   *will* be finished, or is *partial*, is not closure.
3. The assurance gate composes the same check independently (`unfinished closure justification: <id>`),
   so a pre-validated registry is not silently trusted.

Non-`SATISFIED` states are exempt (an OPEN/PARTIAL item's prose may legitimately say "partial").

## Verification (orchestrator re-ran, verbatim)

```
$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ...            # clean

$ cargo test --offline --test obligations
running 35 tests
test result: ok. 35 passed; 0 failed

$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --check
CHECK_OK                       (the seed's TELOS.001/.002 justifications are clean)

$ tools/cap.sh 12G -- cargo test --offline --all-targets
  <all suites: test result: ok, 0 failed>   (todo_inventory 13, episteme_import 18 intact)
```

New controls: `satisfied_closure_without_revision_is_refused`,
`satisfied_closure_future_tense_is_refused`, `satisfied_closure_partial_word_is_refused`,
`satisfied_closure_with_clean_justification_is_accepted`,
`gate_also_flags_unfinished_justification` (unit-tests the public helper the gate composes, because
no public constructor admits a marker-laden SATISFIED registry — the honest option, stated).

## Scope — what remains open

- TELOS.008 still open for: wrong-theorem / wrong-artefact *binding* beyond per-file digests,
  dependency-digest **propagation** across the graph, "unrelated reference carrying the same id",
  and "missing/duplicate transitive closure".
- The marker list is a heuristic on English; it is a *floor* on honesty, not a proof of completion.
  A vetted `SATISFIED` still requires its decisive command's result (TELOS.035/.036).
- No coverage change: still 48/898.

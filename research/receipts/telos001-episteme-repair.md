# TELOS.001 — Episteme P0 repair: root cause, correction, controls

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Obligation:** TELOS.001 (and the Episteme half of TELOS.028).
- **Status:** **P0 gate satisfied** — the full `cargo test --all-targets` suite is green (0 failed);
  `clippy -D warnings` and `fmt --check` clean.

## The failure (reproduced)

```
cargo test --locked --all-targets    # exit 101
tests/episteme_import.rs:
  the_axis_a_record_carries_the_in_sample_scope ... FAILED
  every_declared_experiment_is_imported_except_the_unmeasured_target ... FAILED
  the_store_round_trips_with_every_derivation_intact ... FAILED
```

Reproduced on clean HEAD (`99729f5`) with the work stashed, so the failures predate the current
cycle.

## Root cause

`src/episteme/import.rs::plan_axis_a` reads the **historical** 36-task solver split from the
**live** `README.md`:

```rust
receipt_text(root, oid("obs/axis-a/solver-split")?,
             "README.md", "**Solver split:** 0 of 36 are solver-free", official_run())
```

`README.md` legitimately drifted to `**Solver split:** 1 of 48 …` when coverage moved 36 → 48
(commit `4934f94`). The anchor is no longer present, so `plan_axis_a` returns `Err`, the
`exp/axis-a/official-36` experiment becomes unresolved, and three tests fail. **A historical
measurement was anchored to a document that tracks the present.** The reported "heading drift in
§8.2" is the same defect seen from the other side: the fact belongs in the historical receipt.

## Correction

- `plan_axis_a` now reads the solver split from the historical receipt `research/receipts/
  xliii-axis-a.md` §8.2 — `Solver split: 0 of 36 are solver-free` — not from `README.md`. This
  preserves the historical 36-task claim and decouples it from live-document drift.
- `anchor_line` now **refuses an ambiguous anchor** (more than one matching line) instead of
  silently taking the first match.
- No expected count was changed; no experiment was removed; no threshold was weakened. The
  `exp/axis-a/official-36`, `obs/axis-a/pass-at-1` derivation, reported-vs-verified distinction,
  negative-experiment ordering, determinism and idempotence are all preserved (existing tests
  unchanged and passing).

## Controls added (TELOS.001 required tests)

Unit controls (`src/episteme/import.rs`, `mod anchor_controls`):

- `a_harmless_heading_change_does_not_destroy_identity` — evidence identity is the content
  sentence, independent of Markdown heading level/decoration.
- `a_missing_anchor_is_refused_not_guessed` — missing evidence refuses.
- `an_ambiguous_anchor_is_refused_not_resolved_to_the_first_match` — ambiguous evidence refuses.
- `a_conflicting_number_is_refused` — the live `1 of 48` line does not satisfy the historical
  `0 of 36` measurement.

Integration control (`tests/episteme_import.rs`):

- `the_solver_split_is_sourced_from_the_historical_receipt` — the imported solver-split is
  `ReportedByReceipt` and carries `0 of 36`; since the live README no longer holds that sentence,
  the value can only have come from the historical receipt.

Existing controls retained: idempotent re-import (`a_second_import_appends_nothing_and_moves_no_
digest`), provenance (`artifact_numbers_are_verified_and_receipt_numbers_are_only_reported`),
derivation reconstruction, and the in-sample 36/898 scope (`the_axis_a_record_carries_the_in_sample
_scope`), which keeps the historical record at 36 rather than the later 48.

## Commands and results (verbatim, under `cap.sh`)

```
$ tools/cap.sh 12G -- cargo test --offline --test episteme_import
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 12G -- cargo test --offline --lib episteme
test episteme::import::anchor_controls::a_conflicting_number_is_refused ... ok
test episteme::import::anchor_controls::a_harmless_heading_change_does_not_destroy_identity ... ok
test episteme::import::anchor_controls::a_missing_anchor_is_refused_not_guessed ... ok
test episteme::import::anchor_controls::an_ambiguous_anchor_is_refused_not_resolved_to_the_first_match ... ok
test result: ok. 4 passed; 0 failed

$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ...            # clean

$ tools/cap.sh 12G -- cargo test --offline --all-targets
  <all suites: test result: ok, 0 failed>
```

## Scope — what this does and does not close

- **Closed:** the P0 regression; the fragile dependence of a historical fact on a live document;
  ambiguity/absence/conflict refusal at the ingestion primitive.
- **Still open:** TELOS.028's SHA-256 test-vector → assertion conversion and the broader
  structured/versioned evidence-ingestion migration. This receipt does not claim those.
- No count changes: coverage stays 48/898.

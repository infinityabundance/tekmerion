# TELOS.002 — evidence-driven obligation registry (core)

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Obligation:** TELOS.002 (canonical obligation registry), advancing TELOS.004 (state model),
  TELOS.005 (evidence-driven closure, keyword immunity) and part of TELOS.008 (adversarial
  robustness).
- **Status:** the registry, strict validator, derived dashboard and CLI are implemented and
  **green** (`cargo test`/`clippy -D warnings`/`fmt` clean). `research/obligations.json` validates;
  `TELOS.001` and `TELOS.002` are `SATISFIED`, 41 obligations `OPEN`.

## What was built

| file | role |
|---|---|
| `src/obligations.rs` | registry types (`Obligation`, `Evidence`, `Closure`, `Registry`), strict loader, validator, derived `Summary` |
| `src/bin/obligations.rs` | `obligations [--registry <path>] [--json]` CLI; `REGISTRY_INVALID …` + non-zero exit on failure |
| `tests/obligations.rs` | 11 adversarial controls |
| `research/obligations.json` | seed registry for TELOS.001–042 (+ `TELOS.008b`), 43 entries |

Uses only `std` + the repo's hand-rolled `tekmerion::tools::json` (no new dependencies).

## Validation rules enforced (TELOS.008 subset)

Refuses (with a descriptive `Err` naming the id and rule): duplicate `id`; `dependencies` naming an
absent obligation; dependency cycles (incl. self-dependency); `supersedes` cycles;
`SATISFIED` without a `closure` record; `SATISFIED` without evidence where every entry has non-empty
`path` and `revision`; `SATISFIED` while a dependency is not `SATISFIED`/`SUPERSEDED`; a non-null
`closure` with empty evidence; `state`/`execution`/`assurance` values outside the declared sets.
Loading is deterministic and id-sorted.

## Evidence-driven closure, not prose (TELOS.005)

`state` is explicit and authoritative. The validator and summary never infer or upgrade state from
words in `title`/`acceptance`/`detail`. Control `prose_keywords_cannot_confer_closure` sets a title
and acceptance to "done fixed complete accepted" and proves the obligation stays `OPEN`, is counted
actionable, and appears in no satisfied set.

## Adversarial controls (all pass — verbatim)

```
$ cargo test --offline --test obligations
running 11 tests
test blocked_by_tracks_dependency_state ... ok
test closure_with_empty_evidence_is_refused ... ok
test duplicate_id_is_refused ... ok
test dependency_cycle_is_refused ... ok
test prose_keywords_cannot_confer_closure ... ok
test loader_is_id_sorted ... ok
test satisfied_with_unsatisfied_dependency_is_refused ... ok
test satisfied_without_closure_or_evidence_is_refused ... ok
test supersession_cycle_is_refused ... ok
test unknown_dependency_is_refused ... ok
test seed_registry_loads_and_telos_001_and_002_are_satisfied ... ok
test result: ok. 11 passed; 0 failed
```

`blocked_by_tracks_dependency_state` is the change-sensitivity control: when a dependency flips from
OPEN to SATISFIED (with valid closure+evidence), the derived `blocked_by` map changes accordingly.

## CLI (verbatim)

```
$ cargo run --offline -q --bin obligations -- --registry research/obligations.json
REGISTRY_OK obligations=43
STATE OPEN 41
STATE SATISFIED 2
ACTIONABLE 41
  TELOS.001 evidence=true
  TELOS.002 evidence=true
```

`cargo clippy --offline --all-targets -- -D warnings` is clean; `cargo fmt --all -- --check` is clean;
the full `cargo test --all-targets` suite is green.

## Scope — what this closes and what remains

- **Closes:** TELOS.002 (registry + validator + CLI + tests established). Advances TELOS.004 (state
  model, separate `execution` and `assurance` dimensions) and TELOS.005 (evidence-driven closure,
  keyword immunity).
- **Remaining (honest):** TELOS.008's full adversarial list is not exhausted — wrong-theorem /
  wrong-revision *digest binding*, dependency-digest change detection, "partial evidence presented as
  complete", "future-tense promise presented as execution", and "unrelated reference carrying the
  same id" are not yet mechanised (the seed uses path+revision strings, not content digests). TELOS.003
  (full historical inventory) and TELOS.006/.007 (duplicate/stale reconciliation into the registry) are
  still open — the registry currently seeds the TELOS programme, not the 1,318-box history.
- No coverage change: still 48/898.

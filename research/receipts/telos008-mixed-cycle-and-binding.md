# TELOS.008 — P0 soundness: mixed-edge cycles, all-evidence binding, strict gate

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Addresses the review's new P0/P1 registry findings** (mixed-edge circular justification; a hash
  does not establish adequacy when other entries are unbound; gate permitting omitted inputs).

## P0-A — Mixed-edge circular justification (fixed)
Dependency cycles and supersession cycles were checked **separately**, so a cycle formed by
combining the two edges could pass. Now the validator builds the **union** graph — `id → dep` for
each dependency, and `id → superseder(id)` for each `SUPERSEDED` id — and refuses any cycle with
`TELOS.008 mixed-cycle`, naming an id on the cycle. Control:
`mixed_dependency_supersession_cycle_is_refused` (A→B dependency, B→C supersession, C→A dependency:
each single-edge graph acyclic, union cyclic → refused).

## P0-B — A satisfied obligation's evidence must be fully bound (fixed)
Previously only *one* digest-bound entry was required, so a receipt could stay fixed while a cited
implementation artefact changed. Now **every** evidence entry of a `SATISFIED` obligation must carry a
digest, or it is refused (`TELOS.008 unbound-evidence`, naming id and path). The seed's four unbound
`kind:"artifact"` entries on TELOS.002 were removed; TELOS.001/.002 now cite only digest-bound
receipts + acceptance receipts, all `OK` under `--verify`. Controls:
`satisfied_with_an_unbound_evidence_entry_is_refused`, `satisfied_with_all_evidence_bound_is_accepted`,
`seed_satisfied_evidence_is_fully_bound`.

## P1 — Strict gate mode (fixed)
`--check --strict` fails closed: a missing/unreadable blockers or dispositions file is
`CHECK_FAIL missing <input>: <path>` and non-zero exit. Non-strict `--check` keeps the lenient
development behaviour. Pure helper `strict_gate_inputs(...)` is unit-tested.

## Verification (orchestrator re-ran, verbatim)

```
$ cargo clippy --offline --all-targets -- -D warnings      # clean
$ cargo test --offline --test obligations                  # 60 passed (55 + 5 new)
$ cargo test --offline --lib                               # 201 passed
$ target/debug/obligations … --check                       # CHECK_OK
$ target/debug/obligations … --check --strict              # CHECK_OK
$ target/debug/obligations … --verify                      # VERIFY_OK
$ tools/cap.sh 12G -- cargo test --offline --all-targets   # green
```

## Still open (honest)

- **Immutable-looking ≠ immutable (P1).** A 40-hex revision is format-validated; the resolver does
  not yet check that the (revision, path) pair maps to the expected artefact bytes at that commit.
  That needs a repository-aware resolver.
- **Transitive subject invalidation.** All evidence is now bound, but if an artefact the receipt
  describes changes without re-binding, nothing forces re-verification of the *claim*; only the cited
  bytes are checked. Revision-vs-current-HEAD staleness is not yet computed.
- **Keyword refusal is not semantic verification (P1).** The unfinished-work word check is a floor,
  not a proof; typed acceptance predicates replace it eventually.
- The dependency graph is still empty (0 edges); populating it and wiring to Episteme remains.
- No coverage change: still 48/898.

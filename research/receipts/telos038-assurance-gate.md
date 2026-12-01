# TELOS.037 / TELOS.038 — executable assurance gate

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Advances:** TELOS.037 (evidence-derived dashboard/gate), TELOS.038 (gate discipline), TELOS.005/.015.
- **Status:** implemented and green. It is a **composition** of existing checks into one derived
  pass/fail; it does not replace the individual gates and does not waive any.

## What it is

`assurance_gate(registry, blockers, root, dispositions_json) -> GateReport { violations, ok }`
composes, deterministically (violations sorted):

1. **Evidence** — `verify_evidence`: any `SATISFIED` obligation whose cited bytes are missing/mismatched
   yields `stale evidence: <ids>`.
2. **Blockers vs registry** — an `OPEN` blocker naming a `SATISFIED` obligation yields
   `open blocker on satisfied obligation: <id>` (computed here, not assumed from prior validation).
3. **Triage hygiene** — if a dispositions ledger is supplied: `items` non-empty, every item
   `AWAITING_REVIEW`, and **no** completion word (`SATISFIED|DONE|COMPLETE|FIXED`); otherwise a
   violation.

CLI: `obligations --check [--registry …] [--root …] [--blockers …] [--dispositions …]` prints
`CHECK_FAIL <violation>` per violation to stderr and exits non-zero, or `CHECK_OK` and exits 0.
Existing `--verify`, `--dashboard`, `--json` and plain summary are unchanged.

## Result on the real repository (verbatim)

```
$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --check
CHECK_OK            (exit 0)
```

That is a *derived* statement: verified evidence digests + validated blockers + 189
`AWAITING_REVIEW` dispositions, with no completion words. It is the same facts the individual
commands report, composed into one admission decision — not a new authority.

## Commands (re-run by the orchestrator, verbatim)

```
$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ...            # clean

$ cargo test --offline --test obligations
running 30 tests
test result: ok. 30 passed; 0 failed

$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --check
CHECK_OK

$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --verify
VERIFY_OK

$ tools/cap.sh 12G -- cargo test --offline --all-targets
  <all suites: test result: ok, 0 failed>   (obligations 30, todo_inventory 13, episteme_import 18)
```

New controls: `gate_ok_on_clean_inputs`, `gate_fails_on_tampered_evidence`,
`gate_fails_on_open_blocker_for_satisfied`, `gate_fails_on_disposition_completion_word`,
`gate_is_deterministic`.

## Scope — what remains open

- The gate composes *existing* checks; it is not the full TELOS.038 fifteen-gate issuance regime. It
  does not yet cover G01–G15 individually, nor G08 independence (shared-translator agreement), nor
  G13 preservation, nor G15 dependency-digest propagation. Those remain open.
- The 79 PARTIAL + 96 BLOCKED historical items are still `AWAITING_REVIEW` (this gate only enforces
  that the triage ledger stays honest, not that each item is adjudicated).
- Registry still standalone vs Episteme/lifecycle (TELOS.015). No coverage change: still 48/898.

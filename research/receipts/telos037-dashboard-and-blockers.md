# TELOS.037 — evidence-derived dashboard, blocker records; TELOS.006 — duplicate ≠ dependency

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Advances:** TELOS.037 (dashboard + blocker inventory), TELOS.006 (do not conflate duplication
  with dependency), TELOS.004 (state model surfacing).
- **Status:** implemented and green. Both obligations remain **open** (see Scope).

## TELOS.006 — duplication is not dependency

- **Load-time rule:** an id may not appear in both `dependencies` and `equivalent_obligations` of the
  same obligation (refused, `TELOS.006`). `equivalent_obligations` may still name historical ids
  absent from the registry.
- **Equivalence confers no closure.** `equivalent_obligations` never affects `actionable`,
  `blocked_by` or `satisfied`. Control: A equivalent to B, B `SATISFIED` ⇒ A stays `OPEN` and
  actionable.

## TELOS.037 — blocker records + derived dashboard

- **`research/blockers.json`** — blocker records with `obligation, acceptance, root_cause,
  failing_command, exit_status, environment, dependency, resolution, verification_command,
  required_evidence, workstream, last_revalidated, status`. Loaded and validated against the
  registry: unknown `obligation` refused; an `OPEN` blocker on a `SATISFIED` obligation refused
  (stale blocker); unknown status refused; `last_revalidated` must be `YYYY-MM-DD`-shaped.
- **Derived dashboard** (`Registry::dashboard(&Blockers)`), never cached: state counts, actionable
  set, per-status blocker counts, and `critical` = non-closed obligations ranked by **transitive
  reverse-reachability** (how many other obligations depend on them), sorted `dependents` desc then
  id asc. The dependency graph is validated acyclic, so the reverse walk terminates.
- **CLI** `--dashboard [--blockers <path>] [--json]`; missing blockers file prints `BLOCKERS_ABSENT`
  and continues. Existing `--verify`, plain summary and `--json` summary are unchanged.

Seed blockers (honest, current), all OPEN and referencing non-satisfied obligations: `TELOS.032`
(tripling close needs the full word environment), `TELOS.015` (registry not yet folded into
Episteme/lifecycle), `TELOS.033` (remaining arithmetic mechanisms).

## Commands (re-run by the orchestrator, verbatim)

```
$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ...            # clean

$ cargo test --offline --test obligations
running 25 tests
test result: ok. 25 passed; 0 failed

$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --dashboard
DASHBOARD
STATE OPEN 41
STATE SATISFIED 2
ACTIONABLE 41
CRITICAL <id> 0            (seed declares no dependencies yet; exercised by the A←B←C control)
BLOCKERS OPEN 3
BLOCKERS RESOLVED 0
BLOCKERS STALE 0

$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --verify
VERIFY_OK

$ tools/cap.sh 12G -- cargo test --offline --all-targets
  <all suites: test result: ok, 0 failed>
```

New controls (25 total, all pass): `equivalence_does_not_confer_closure`,
`a_dependency_cannot_also_be_an_equivalent`, `blocker_on_unknown_obligation_is_refused`,
`open_blocker_on_satisfied_obligation_is_refused`, `blocker_status_outside_enum_is_refused`,
`dashboard_critical_counts_transitive_dependents` (A←B←C ⇒ 2/1/0),
`dashboard_changes_when_a_state_changes`, `seed_blockers_validate_against_registry`.

## Observed defect (pre-existing, not introduced here; not fixed)

The plain summary path uses `println!`, which panics on `SIGPIPE` when its output is piped into a
reader that closes early (e.g. `| head`). This is pre-existing behaviour of the untouched summary
code, not a regression from this change; recorded here so it is not lost. A robust CLI should handle
`EPIPE`. Tracked as a CLI-hardening follow-up, not part of TELOS.037's acceptance.

## Scope — what remains open

- **TELOS.006:** the disjointness + non-closure rules are in; the *content* reconciliation of the
  duplicate groups (ALE.S5/ALE.09, ALE.15/APO.7/RV.11, etc.) into distinct acceptance predicates is
  still to be encoded into the registry itself.
- **TELOS.037:** dashboard/blockers exist, but they are not yet **wired to Episteme/lifecycle**, the
  blocker records have not been **revalidated against the live environment** (a blocker from
  yesterday is not evidence it exists today), and invalidation still rests on per-file digests rather
  than propagated dependency digests.
- Registry still standalone; folding into Episteme/lifecycle (TELOS.015) remains the architecture
  follow-up. No coverage change: still 48/898.

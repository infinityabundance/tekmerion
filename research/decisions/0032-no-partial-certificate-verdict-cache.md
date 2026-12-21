# 0032 — No partial certificate verdict/stage cache (T11.130.16)

- **Status:** Accepted (explicit refusal to add a cache; no new trusted path,
  no dependency and no verdict-path change)
- **Date:** 2026-12-21
- **Task:** T11.130.16 (observability hardening: preemptive budgets, partial
  certificate checkpointing, cross-platform)
- **Decision record:** `research/decisions/0032-no-partial-certificate-verdict-cache.md`
- **Related:**
  - `research/receipts/t11_130_16-observability-hardening.md`
  - `research/receipts/t11_133_6_plan_estimator.md` §2 (native engine exposes
    no stage cache)
  - `research/decisions/0014-sealed-safe-acceleration-architecture-and-cache-policy.md`
    (prohibited cache classes include target certificates and proofs)
  - `src/tools/verify.rs` (`build_certificate_report.cache_reuse`,
    `build_pause_doc`) and `src/tools/estimator.rs` (engine policy note)

## Context

T11.130.16 asks whether a sound bounded partial certificate checkpoint could
be added without treating unverified tree state as trust. The tempting shape
is to persist completed diagnostic stages (`parse`, `digests`, `cnf`,
`encoding`, `lrat_grammar`, `lrat_accept`, `root`) or intermediate parsed
certificate objects keyed by file hash and resume a stopped/interrupted run
from the last completed stage.

## Decision

1. **Do not add a partial certificate stage/verdict cache.** Certificate
   verification is a single native kernel pass whose only authoritative verdict
   producer is `crate::native::check` (which replays every step, re-parses the
   CNF, re-bit-blasts the conclusion and re-runs `native::lrat::check`). A
   resumed certificate run therefore re-executes all nine `refcheck` stages
   from `read` with `cache_reuse.hit=false`, `hits=0`, `misses=0`.
2. **Invariant.** No bytes derived from an in-progress or interrupted
   certificate run — parsed certificate, CNF clauses, bit-blast clauses, LRAT
   parsed state, partial clause database, per-stage `Ok` rows, or any partial
   theorem — are persisted or reused as trust, evidence, or a deciding verdict.
   Only the run journal/result and the explicit pause document are persisted;
   they record what happened and are never consumed as a checker verdict.
   `--resume` validates the recorded spec/input digests and otherwise restarts
   safely in a new run; it never hydrates checker state from disk.
3. **Why caching is not sound here (not merely unjustified):**
   - The single-pass LRAT checker's logical result is a property of the
     complete ordered derivation, clauses and deletions (`lrat::check`); a
     checkpoint of the clause database or a prefix acceptance is intermediate
     unverified state. Reusing a prefix without replaying from the trusted
     certificate input would make that state part of the trusted base, which
     AGENTS.md §9 forbids without a decision record and a new proof of
     noninterference.
   - The diagnostic stages in `refcheck` are not independent proof objects:
     stage `root` re-runs `native::check`, and `lrat_grammar`/`lrat_accept`
     come from one combined parse+replay pass. Caching `Ok` rows would at best
     skip diagnostics, and any bug or stale entry could report a stage as
     accepted while the authoritative kernel path was never re-run.
   - Content-addressing inputs by file SHA-256 binds identity but not
     soundness of derived state; it would still require re-verifying the
     derived state, which is the work being avoided. The verifier has no
     oracle that can certify a cached partial clause database without replay.
   - The existing sound reuse mechanism is evidence reuse at the completed-run
     boundary (`flight_recorder::validate_reusable_evidence`), which requires
     a completed `verified` result, journal integrity/replay, receipt hash and
     policy/checker bindings; it is not partial-state caching. Diagnostic-only
     claim role reuse binds the role path, declared digest, recomputed digest
     and cached `RoleResult` identity and still re-validates the file digest.
4. **What is deliberately not cached:** all certificate stage outputs, parsed
   trees/terms, CNF/LRAT payloads, `lrat::check` clause maps, `Theorem`
   objects, per-stage acceptance rows, and interrupted-run partial results.
   In-memory values exist only within one worker invocation and are dropped
   when it ends.
5. **Resumability and bounded memory are preserved:** pause/resume remains
   journal-based and re-executes the certificate from `read`; interruption
   inside a long stage yields `Outcome::Interrupted` and a `resource-exhausted`
   or `interrupted` CLI outcome (exit 8/7) with no verdict. No checkpoint
   cache adds memory or disk growth.

## Consequences

- No new cache files, schemas, directories or invalidation paths are added.
- If a future task proposes a partial certificate cache, it must first show
  the cached state is either re-verified authoritatively on every use or is
  itself a proof object in the trusted base under a new decision record; it
  must bind identity and integrity and demonstrate noninterference with
  verdict semantics.
- The CLI/report notes (`cache_reuse.note`, pause document note) state
  explicitly that no partial verdict or unverified stage state is reused, and
  the T11.130.16 test suite asserts this honesty alongside pause/resume.

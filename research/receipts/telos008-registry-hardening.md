# TELOS.008 — registry hardening: immutable revisions, evidence-backed supersession, actionable staleness

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Addresses the review's registry findings** (declare-vs-establish gap, mutable revision,
  `SUPERSEDED` false-closure path, `STALE`/`REGRESSED` not actionable).
- **Status:** implemented and green; TELOS.008 remains open for the un-run-command and
  dependency-digest-propagation parts (see Scope).

## Fixes

1. **Immutable evidence identity (A).** Every evidence entry of a `SATISFIED` obligation must have a
   `revision` that is a 40-hex git commit or a 64-hex content digest. `"staging"`/branch names are
   refused (`TELOS.008 immutable-revision`). Seed revisions updated to the immutable commit SHAs at
   which the evidence was recorded (`690705f…` for TELOS.001, `172f98b…` for TELOS.002); the content
   `digest` values are unchanged, and `--verify` still passes.

2. **Evidence-backed supersession (B).** The old rule treated `SUPERSEDED` as automatically closed —
   a false-closure path. Now:
   - a `SUPERSEDED` obligation must be superseded by some obligation (dangling supersession refused,
     `TELOS.008 supersession`);
   - a dependency is **discharged** only if it is `SATISFIED`, or `SUPERSEDED` and its supersession
     chain (visited-set guarded against cycles) reaches a `SATISFIED` obligation;
   - rule 5 (a `SATISFIED` obligation needs discharged dependencies) and `Summary.blocked_by` both use
     `is_discharged`.

3. **Actionable staleness (C).** `Summary.actionable` / `Dashboard.actionable` now include `STALE`
   and `REGRESSED` alongside `OPEN`/`PARTIAL`/`BLOCKED`.

## Verification (orchestrator re-ran, verbatim)

```
$ grep -c '"revision": "staging"' research/obligations.json
0

$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ...            # clean

$ cargo test --offline --test obligations
running 40 tests
test result: ok. 40 passed; 0 failed

$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --check
CHECK_OK
$ cargo run --offline -q --bin obligations -- --registry research/obligations.json --verify
VERIFY_OK

$ tools/cap.sh 12G -- cargo test --offline --all-targets
  <all suites: test result: ok, 0 failed>
```

New controls: `satisfied_evidence_revision_must_be_immutable`,
`satisfied_evidence_revision_commit_sha_is_accepted`, `dangling_supersession_is_refused`,
`superseded_dependency_requires_satisfied_superseder`, `stale_and_regressed_are_actionable`.
Existing tests unchanged in assertion; fixtures that used `"staging"` now use a 40-hex constant.

## Scope — what remains open

- **Declare vs establish.** The registry still does not *execute* an obligation's acceptance command
  or independently establish that its criterion is satisfied; it validates evidence records
  (immutable revision + content digest via `--verify`) and refuses dishonest closures. Running
  arbitrary acceptance commands at load is a security/sandbox problem, not a loader concern — it
  belongs to a separate, explicit "acceptance runner" that records real results (future work).
- Dependency-digest **propagation** across the graph is still not enforced; only per-entry file
  digests exist.
- `equivalent_obligations` may still name historical ids absent from the registry (by design);
  the historical crosswalk (TELOS.040) remains.
- No coverage change: still 48/898.

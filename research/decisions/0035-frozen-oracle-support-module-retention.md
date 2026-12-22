# 0035 — Retain the frozen-oracle support-module closure as frozen-oracle support

- **Status:** Accepted
- **Date:** 2026-12-22
- **Author:** T11.131.9 subagent under the orchestrator brief
- **Decision record:** `research/decisions/0035-frozen-oracle-support-module-retention.md`
- **Related:**
  - `research/receipts/t11_131_9_oracle_closure_and_suite_fixes.md`
  - `research/rust-oracle-manifest.json`
  - `research/rust-port-deletions.json`

## Context

T11.131.8 retired the non-frozen Python sources. Two frozen reference oracles
(`tools/redteam_corpus.py`, `tools/redteam_pipeline.py`) import and invoke a
transitive set of Python support modules. After the retirement their replay
exited with `ModuleNotFoundError` (and later missing invoked helper scripts),
so the frozen-oracle differential replay was 45/47 rather than 47/47.

The minimal transitive closure computed from pre-retirement commit
`d8aa70e2^` consists of 14 imported modules and 3 invoked helper scripts:
`tools/acceleration_policy.py`, `tools/answer_version.py`,
`tools/attempt_budget.py`, `tools/attempt_ledger.py`,
`tools/claim_assessment.py`, `tools/current_evidence.py`,
`tools/evidence_dimensions.py`, `tools/instruction_sim_cache.py`,
`tools/lemma_cache.py`, `tools/library_trust_guard.py`,
`tools/math_state_snapshot.py`, `tools/preserve_binaries.py`,
`tools/sealed_clean_batch.py`, `tools/sealed_clean_capture.py`,
`tools/sealed_clean_image.py`, `tools/sealed_preflight.py`, and
`tools/sealed_spend_gate.py`.

## Decision

1. Restore exactly those 17 support modules from `d8aa70e2^` byte-identically
   into `tools/`. No unrelated deleted Python file is restored and no frozen
   oracle is edited.
2. Retain them formally in `research/rust-oracle-manifest.json` as entries in
   `oracles` with `"support_module": true`, `"real_repo_replay": false`,
   `retention: "frozen-oracle-permanent"`, `role` naming the support dependency,
   `native_counterpart` pointing at the existing native Rust module/binary, and
   `notes` recording the transitive-dependency restoration. `oracle_parity
   --verify-freeze` therefore hash-verifies every support module, and the
   manifest parser rejects a `support_module` entry that claims
   `real_repo_replay: true`.
3. Keep them out of `research/rust-port-deletions.json` (they are on disk and
   retained, not deleted), keep their inventory override status `ported` with
   the existing port receipt/notes (they were ported; the Python file is the
   retained frozen support reference, not runtime production code), and let
   `port_acceptance` report them frozen-oracle-retained. The deletion ledger
   and inventory both keep 322 total files (29 retained/ported, 293 retired).
4. This does not add a trusted verdict path or widen the trusted base: the
   frozen reference oracles and their support modules are never production
   verdict authority; they are read-only reference dependencies used only by
   the frozen-oracle differential replay harness.

## Consequences

- The frozen-oracle replay passes 47/47 cases (45 byte-identical, 2
  decision-canonical redteam cases) and `oracle_parity --verify-freeze` reports
  29 verified manifest entries.
- `python_runtime_gate` allowlists the retained support modules through the
  manifest; a restored support module cannot also be listed as a deletion
  ledger entry (the inventory refuses that state), and a new gate test pins
  the retained/verified/ported/not-deleted/allowlisted invariants.
- Existing tests/counts that pinned the 12-oracle / 310-retired / 12-ported
  state are updated to the exact new 29 retained / 293 retired / 29 ported
  state.

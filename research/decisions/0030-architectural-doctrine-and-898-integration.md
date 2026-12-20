# 0030 — Architectural doctrine and 898/898 integration (T11.126.8)

- **Status:** Accepted (architecture/doctrine adoption and tracked-progress
  instrument; no coverage, reserve, admission, kernel, provenance, trusted-base
  or sealed-policy verdict is changed)
- **Date:** 2026-12-20
- **Author:** T11.126.8 implementation subagent under the repository-owner
  review brief
- **Decision record:**
  `research/decisions/0030-architectural-doctrine-and-898-integration.md`
- **Canonical doctrine:** `research/DOCTRINE.md`
- **Tracked progress instrument:** `tools/doctrine_progress.py` producing
  `research/doctrine-progress.json` / `research/doctrine-progress.md`
  (`--check` fails closed on stale/missing/invalid reports)
- **Related decisions:**
  - `research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md`
    (layered snapshots and trust fence; unchanged)
  - `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`
    (memory accounting and reserve policy; unchanged)
  - `research/decisions/0029-runtime-stage-cgroup-gate.md`
    (permanent overall gate and supplemental runtime-stage scope; unchanged)
  - `research/decisions/0020-coverage-frontier-levels-2-4-and-noninterference.md`
    (capability frontier; unchanged)
- **Tasks:** T11.126.8 (integrates the T11.126.4/.5/.6/.7/.12/.13/.14 work and
  existing snapshot/canonicalisation/provenance/adjudication tools).

## Context

The programme has strong prototype mechanisms and precise measurement discipline,
but no single statement of the architectural invariants that link memory
efficiency to the non-negotiable 898/898 objective, and no tracked report that
would fail when those invariants or their supporting evidence go stale. The
existing pieces are:

- mathematical transactions, persistent DAG/weak interning, snapshot isolation,
  rollback and compact obstruction records (`tools/mathematical_transaction.py`,
  `t11_126_4`);
- measurement taxonomy, pinned baseline 404,275,200 B, matched-policy and
  supplemental runtime-stage cgroup gates (`tools/memory_ledger.py`, decision
  0029, `t11_126_5`, `t11_126_12`, `t11_126_13`);
- failed-construction scaling and immutable snapshot restore
  (`tools/failed_construction_benchmark.py`, `t11_126_6`);
- compact content-addressed evidence storage (`tools/evidence_store.py`,
  `t11_126_7`);
- source-level attempt-scoped bridge cache cleanup (`tools/bridge.ml`,
  `tools/bridge_fwd_mont.ml`, `t11_126_14`);
- layered snapshots (`tools/math_state_snapshot.py`, decision 0017), coverage
  frontier (`tools/coverage_frontier.py`), self-containment/clean-provenance
  status tools, and the committed coverage ledger (279/898 accepted, 619
  unsupported).

## Decision

1. **Adopt the seven-invariant doctrine in `research/DOCTRINE.md`.** The
   invariants are: never compute twice what can be snapshotted; never solve
   twice what can be canonicalised; never prove individually what can be
   generalised; never reconstruct what can be incrementally extended; never
   expand what can be represented compactly; never retain what is mathematically
   dead; never search blindly where an exact obstruction can guide discovery —
   with the operating discipline "fail cheaply, discover efficiently, remember
   selectively, verify rigorously". Optimisation may change cost only, never
   assurance.

2. **Track the nine multipliers with explicit status and evidence.** The
   canonical table is in `research/DOCTRINE.md` §3 and in every generated
   report. Status vocabulary is `implemented` (production-wired and measured),
   `prototype` (tested standalone/subsystem mechanism), or `open` (no concrete
   mechanism). Current honest status: all nine multipliers are **prototype**
   overall — snapshots, canonicalisation, generalisation, hash-consing,
   liveness, incremental computation, DSFB (residual-directed discovery),
   dependency-directed invalidation, and memory-aware planning — with the
   bridge attempt-scoped cache cleanup (M5) and the memory measurement/gate
   infrastructure (M9) noted as source-wired/implemented components while their
   full analysis/planning requirements remain open. No multiplier is claimed as
   production-integrated across the 898-task corpus.

3. **Integrate memory efficiency with DSFB, transactions, snapshots,
   canonicalisation, provenance and adjudication without weakening any gate.**
   The common flow is: immutable snapshot -> speculative transaction ->
   incremental/compact canonical representation -> bounded obstruction record on
   rollback -> verified commit (kernel fingerprint + proof digest) -> independent
   provenance/adjudication -> strict admission. Efficiency artefacts may propose
   and schedule; they never replace kernel/official-evaluator verdicts, statement
   or artifact binding, dependency closure, self-containment, provenance rules,
   or sealed noninterference. Obstruction records remain
   `may_exclude=false`. The human-proof-consultation log must remain 0 lines.

4. **Keep 898/898 as the objective and report the strict state honestly.**
   Current measured state is 279/898 official accepted (31.07%), 619
   unsupported, 0 recorded failures, 246 strict self-contained accepted + 33
   pending repair (12 distinct unbound identifiers, 37 occurrences), and 1
   post-lock clean-provenance self-contained accepted row (separate from
   historical coverage and strict self-containment; no independent-construction
   claim). Efficiency work adds zero accepted rows by itself; every future row
   still requires official-evaluator/kernel acceptance and independent
   admission. The tracked next actions are N1 (close the 19th forward-Montgomery
   branch with a general bounded certificate), N2 (promote prototypes into the
   production path with matched measurements), N3 (sanctioned strict-repair
   path), N4 (clean-provenance constructions) and N5 (meet the sub-gigabyte
   completed-proof target).

5. **Adopt `tools/doctrine_progress.py` as the tracked-progress instrument.**
   It reads only committed reports/receipts (read-only; no generated
   `research/axis-a/*`, historical receipt, `.ots` anchor or pinned value is
   modified) and emits compact JSON and Markdown:
   - strict coverage/assurance progress toward 898/898;
   - the 5x/10x/25x/50x/100x peak-memory ladder anchored to the pinned completed
     witness baseline and completed kernel-checked runs;
   - failed-construction scaling, restore and transaction/rollback results;
   - compact evidence storage savings;
   - gate/decision status (pinned baseline 404,275,200 B, matched-policy
     overall gate fail at ratio 1.243496, supplemental runtime-stage gate pass
     at ratio 1.017844, compile-policy classification, decision 0027/0029
     status);
   - open blockers (19th branch with 12 residual binary atoms at limit 4 and
     peak cgroup 1,233,027,072 B; sub-gigabyte completed-proof target not met
     against 1 GiB = 1,073,741,824 B; 619 unsupported rows; 33 pending strict
     repairs);
   - the seven-invariant and nine-multiplier status tables and next actions.
   `--check` fails closed when the tracked report is missing, stale relative to
   any declared source digest, missing required fields/invariants/multipliers,
   references a missing mechanism/evidence path, reports an inconsistent ladder
   or blocker, has a tampered pinned baseline, or finds the proof-consultations
   log non-empty.

6. **No memory-ladder overclaim.** The completed checked witness runs in the
   integration receipts are 333,594,624 B (T11.126.12 current witness, raw
   1.211876x to the pinned 404,275,200 B) and 348,102,656 B (T11.126.14, raw
   1.161368x). No 5x/10x/25x/50x/100x rung is met, and no gate-verified pinned
   reduction is claimed: the permanent-pin comparison is `not_comparable` on
   compile policy, and the runtime-stage pass is supplemental. The ladder stays
   anchored to completed runs; incomplete resource-limited executions are never
   compared with completed ones.

7. **Scope and honesty conditions.** Answer text and protected proof paths
   (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`,
   `.bench/toplevel-thms/*.ml`) are never read, listed or modified. No heavy
   proof run is part of this task. No coverage, reserve, admission, kernel,
   soundness or provenance verdict changes. No evidence blob over 8,388,608 B
   is committed (report JSON 45,525 B, Markdown 22,157 B).

## What did not change

- `research/axis-a/*` ledgers, dashboards and `research/axis-a/proof-consultations.jsonl`
  were not modified (`proof-consultations.jsonl` remains 0 lines).
- `tools/memory_ledger.py` pinned baseline 404,275,200 B (sha256
  `bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`),
  thresholds, decision 0029 scope and all historical receipts/measurements
  remain unchanged.
- Sealed/frozen evidence, pinned attempt-2 answer, proof/bridge code, `.ots`
  anchors and `TODO.md` were not modified.
- Git and publishing are handled by the orchestrator.

## Consequences

- Memory-efficiency work is now explicitly tied to the seven invariants and
  nine multipliers with tracked evidence, status and next actions rather than
  roadmap expansion.
- A stale, incomplete or unsafe progress report fails closed under `--check`.
- The programme retains the 898/898 objective without weakening assurance,
  provenance or zero-proof-consultation discipline; current coverage remains
  279/898 until sanctioned admissions occur.

## Verification

Receipt `research/receipts/t11_126_8-architectural-doctrine.md` records actual
commands and verbatim outputs for the tracked report, check mode, focused tests,
receipt lint, data extraction and source citations, with honest limitations and
blockers. The doctrine lists the fetched literature sources and separates them
from repository measurements.

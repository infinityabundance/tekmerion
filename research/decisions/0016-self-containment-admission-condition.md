# 0016 — Self-containment as a permanent admission condition and no-prefix replay audit (T11.118.2)

- **Date:** 2026-12-19
- **Status:** accepted for admission tooling/audit; no coverage change
- **Task:** T11.118.2 (P0)
- **Receipt:** `research/receipts/xcii755-self-containment-replay-gate.md`

## Context

T11.118.1 (decision 0015, receipt XCII.747) made self-containment a static,
fail-closed *audit* over the 279 committed accepted answers: 246 self-contained
and 33 unbound against the public query and committed allowlist. It did not make
the condition an admission requirement and did not replay the rows through the
no-prefix sealed environment.

## Decision

1. **Self-containment is a permanent fail-closed admission condition.**
   `tools/answer_self_containment.py::check_answer_files` checks one answer
   byte pair against its public query and the committed allowlist. It is called
   from `tools/evidence_dimensions.py`:
   - in `recompute_bound_observation`, so `--admit-observation`,
     `--admit-strict` on an observation directory/record, and the bound-record
     fold refuse a record with unbound proof-local identifiers or unreadable
     answer/query bytes (`self_containment:unbound:...`,
     `self_containment:answer-unreadable:...` etc.);
   - in `admit_strict` for CSV tables, over the row's certificate and statement
     bytes after the existing authenticity digest checks.

   A missing checker module, allowlist, scanner error, or missing file fails
   closed. `tools/re_adjudicate.py` and `tools/claim_assessment.py` inherit the
   condition through `--admit-observation`.

2. **The 33 unbound rows stay in the ledger for repair or removal review.**
   No coverage row, admission ledger, observation or answer was hand-edited or
   auto-deleted. The replay report lists every unbound row, its unbound
   identifiers, refusal evidence and action
   (`repair-or-removal-review; not auto-deleted; coverage unchanged`).

3. **The all-279-row replay matrix is reproducible and honest about scope.**
   `tools/self_containment_replay.py` verifies every accepted row's static scan,
   committed object/query/answer identities and committed evidence (observation
   capture log/transcript/CheckedVerdict or sealed refusal). A bounded subset
   (11 rows: 8 self-contained, 3 unbound across ARM/x86 and operations including
   the `x25_bignum_defs` helper module and p521) was re-executed sequentially
   with real `tools/sealed_capture.sh` no-prefix captures under a 3G cap and
   300s timeout (justified smaller than the 16G default because the host had
   ~13-14 GiB available, below the 48 GiB required for the 16G cap; prior
   committed x86 rows also used 3G). The other 268 rows are marked
   `evidence-derived` from committed sealed evidence, not claimed as freshly
   re-executed. Results: 8 replay pass, 3 replay unbound; 246 overall pass /
   33 overall unbound; 0 invalid; 0 unrun.

4. **No preloaded image, no human proof files, exposure log zero.**
   Replays pass no `--allow-preloaded-image-dev-corpus`; the library trust guard
   reports `no-preloaded-image-marker`; manifests report
   `upstream_proof=... reachable=no read=no`; the proof tree stays locked and
   `research/axis-a/proof-consultations.jsonl` remains 0 lines.

## Consequences

- Any future admission attempt for an unbound answer fails closed until the
  answer defines its proof-local names (or the target is repaired/removed
  through normal review).
- The replay driver can be extended to more rows with `--replay-task`; its
  `--check` mode verifies the committed matrix and replay log digests without
  re-running HOL.

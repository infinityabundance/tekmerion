# 0042 — Locked proof tree: "proof tree locked, not consulted" as non-measured text-provenance evidence (T11.139.14)

- **Status:** Accepted (owner ruling of 2026-12-26; admission-policy evidence rule;
  no coverage, reserve, kernel, provenance-lock or sealed-policy verdict is changed
  by this record alone)
- **Date:** 2026-12-26
- **Author:** Orchestrator, recording the repository owner's ruling
- **Related:**
  - Owner ruling (2026-12-26): "proof tree locked, not consulted" may stand in
    for the text comparison against the human proof, labelled **not measured**,
    never "zero overlap", with access evidence.
  - Decision 0002 (`research/decisions/0002-constructor-development-without-human-proofs.md`)
  - Decision 0016 (`research/decisions/0016-self-containment-admission-condition.md`)
  - `research/receipts/t11_138_admission_and_p384_regression.md` (§ admission blockers)
  - `research/axis-a/proof-consultations.jsonl` (0 lines)

## Context

The sanctioned admission check currently refuses the kernel-checked synthetic
candidates (`arm.bignum_montsqr_p256_alt`,
`x86.bignum_montsqr_p256_alt`, `x86.bignum_tomont_p384_alt`,
`x86.bignum_tomont_p256`) on the established admission-evidence requirement
`text-provenance-measurement-missing`: a token-LCS comparison against the
upstream human proof cannot be computed while `.bench/s2n-bignum/<arch>/proofs/`
is locked under decision 0002.

These candidates were constructed without exposure to the human proof. The
proof-consultation log is empty, the sealed capture manifests record
`upstream_proof=... reachable=no read=no`, and the locked tree was never read.
For such routines no token-LCS number exists to measure; a refusal that expects
one can never be satisfied without unlocking the tree, which decision 0002
forbids.

## Decision

1. **The owner authorises a distinct, non-measured evidence value for
   routines never exposed to the human proof.** For a candidate routine whose
   construction has never consulted the locked upstream proof, the admission
   evidence may record the text-provenance status as
   `locked_not_consulted`, with the measurement explicitly labelled
   **not measured** and the overlap value recorded as `null` (never `0`, never
   described as "zero overlap").
2. **Access evidence is mandatory and must be recorded with the value.** The
   admission record must bind at least:
   - the locked-tree state under decision 0002 (tree lock unmodified, never
     unlocked or read by the candidate construction),
   - the proof-consultation log (`research/axis-a/proof-consultations.jsonl`
     has no entry for the routine; record its byte digest and line count),
   - the sealed capture manifest fields recording `upstream_proof=... reachable=no read=no`,
   - the candidate construction provenance (`generated:<receipt>` from the
     autonomous engine, no human-proof input), and
   - digests of the evidence files carrying those observations.
3. **Fail-closed.** If the consultation log contains an entry for the routine,
   if the tree is readable or was unlocked, if the access evidence is missing,
   unreadable or contradictory, or if the status cannot be determined, the
   admission check refuses with a named reason
   (`text-provenance-not-consulted-unproven`) and does not admit the candidate.
4. **No other admission requirement is relaxed.** Expected-statement identity,
   object/artifact binding, fresh kernel `CheckedVerdict` with
   `hyp=0`/`frees=0`, self-containment (decision 0016), dependency-closed
   replay, current-emission evidence, construction record, evidence
   dimensions/keys, bound observation and the isolated official-evaluator
   verdict (decision 0043) all remain required and fail-closed.
5. **Historical records are not rewritten.** Existing token-LCS measurements
   and the historical XCII.22 census remain unchanged. `locked_not_consulted`
   is a new per-candidate evidence value only and must not be aggregated into
   an overlap statistic.
6. **Implementation is through the sanctioned tool.** The rule is implemented
   in `src/tools/admit_candidates.rs` (or its successor) and applied
   transactionally with rollback; coverage/ledger files are never hand-edited.

## Consequences

- The `text-provenance-measurement-missing` blocker can be satisfied for
  candidates proven never exposed to the human proof, without unlocking the
  proof tree and without inventing a zero-overlap number.
- A candidate with any proof-consultation evidence still fails closed.
- No coverage changes until the sanctioned tool runs and every other admission
  requirement passes.

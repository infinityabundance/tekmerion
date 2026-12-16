# 0002 — Constructors are developed without human-proof consultation

- **Status:** Accepted
- **Date:** 2026-12-16
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (record drafted with agent assistance on 2026-12-16; no session identifier or model name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0002-constructor-development-without-human-proofs.md`
- **Related receipts:** `research/receipts/xcii667-x86-demont-p384.md` (last consulted case), `research/receipts/xcii668-p384-admission.md` (p384 admission with exposure disclosed), `research/receipts/xcii677-exposure-policy.md` (implementation of this record), `research/receipts/xcii630-obstruction-witness.md` and `research/receipts/xcii648-required-relationships.md` (substitute failure/obstruction witnesses)
- **Related artifacts:** `research/axis-a/construction-exposure.json`, `research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json`, `research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json`

## Context

XCII.667 closed x86 `bignum_demont_p384` and `bignum_demont_p384_alt` through a
decoded shift-cancel construction (`MontShiftCancel` /
`decode_mont_shift_cancel` in `src/tools/emit.rs`). Its receipt §2 records that
both human proof files were read read-only while the decoded construction was
designed, and the two construction records record
`human_proof_consulted=yes`, `exposure_class=development-exposed` and
`independently_constructed=false`. Reading a human proof exposes a constructor:
a target emitted from a consulted shape is development-exposed permanently,
regardless of any later kernel `CheckedVerdict`, and cannot support a sealed
independent-synthesis claim.

The exposure ledger (`research/axis-a/construction-exposure.json`,
`tekmerion.construction-exposure.v1`) classifies targets. It had no
constructor/decoder-level section, so the decoder-level exposure was visible
only in the construction records and the XCII.667 receipt. XCII.677 adds an
additive, clearly labelled top-level `constructors` section with the
`MontShiftCancel` / decoded shift-cancel record and the XCII.667 evidence
pointer, without changing existing target entries or classes. The additive
section is outside the original `v1` schema; `tools/research_dashboard.py`
reads only `targets` and `summary`, so the ledger's displayed summary is
unchanged.

## Decision — standing rule

**Constructors are developed only from failure output, the private corpus and
mutated objects, never from human proofs.**

1. A constructor or decoder must be driven by machine-observable evidence: the
   failing proof output / residual goals, the private development corpus, and
   mutated object/instruction streams. A human proof file is not a design
   input. It is neither read during constructor development nor used to choose
   lemma statements, shapes, constants or close tactics.
2. Failure output and obstruction witnesses are the substitute for inspecting a
   human proof. The obstruction-witness and minimal-relationship APIs
   (`XCII.630`, `XCII.648`) exist to turn a failure into the information needed
   for the next constructor change.
3. If a human proof is nevertheless read while a constructor is developed, the
   affected targets and the constructor are permanently `development-exposed`
   and must be recorded in the construction-exposure ledger and the
   construction records. No kernel check or later rewrite removes that
   exposure.
4. **XCII.667 is the last consulted case.** The x86 p384 shift-cancel decoder is
   recorded as built with human-proof consultation; future constructor work is
   bound by this rule. No target emitted by a consulted constructor may be
   described as clean, sealed or independently synthesised.

## Consequences

- The two x86 p384 construction records keep
  `human_proof_consulted=yes`, `exposure_class=development-exposed` and
  `independently_constructed=false`; they now also state explicitly that the
  shift-cancel decoder was built with consultation and point to this decision.
- The exposure ledger carries an additive `constructors` record naming
  `MontShiftCancel` / `decode_mont_shift_cancel`, its two affected x86 p384
  targets, `human_proof_consulted=yes`, `exposure_class=development-exposed`
  and the XCII.667 §2 evidence pointer.
- Constructor receipts must state whether any human proof was consulted. A
  consulted constructor is development-exposed for all its outputs, even those
  with a sealed `CheckedVerdict`.
- New constructors are developed from failure output, the private corpus and
  mutated objects; obstruction/failure witnesses are the recorded substitute.
- Historical receipts remain unedited. XCII.667 is quoted, not rewritten; its
  exposure is permanent.

## Evidence and receipts

- `research/receipts/xcii667-x86-demont-p384.md` — §2 lines 126-142, read-only
  human-proof inspection and the decoded shift-cancel construction.
- `research/axis-a/construction-exposure.json` — additive `constructors` record
  (XCII.677) plus the existing target entries, which are unchanged.
- `research/axis-a/construction-records/x86.bignum_demont_p384*.construction.json`
  — `exposure.human_proof_consulted=yes`, `exposure_class=development-exposed`,
  `independently_constructed=false`, decoder-consultation note.
- `research/receipts/xcii677-exposure-policy.md` — changes, validations and
  schema limits.
- `research/receipts/xcii630-obstruction-witness.md` and
  `research/receipts/xcii648-required-relationships.md` — failure/obstruction
  witness substitutes.

## Addendum — 2026-12-16 (T11.110.4 / XCII.684): mechanical default-deny proof access

The standing rule above is now mechanically enforced in development by
`tools/proof_access.py` and the receipt
`research/receipts/xcii684-proof-access-lock.md`. The human-proof trees
`.bench/s2n-bignum/arm/proofs`, `.bench/s2n-bignum/x86/proofs` and
`.bench/ml_files` are set to filesystem mode `000` by default; as the running
user owns them, `open` and path `stat` fail with `PermissionError` rather than
succeeding silently. The repository proof roots were left in this locked state.

Consultation is possible only through an explicit, logged unlock:

- `python3 tools/proof_access.py unlock-run --reason <text> --operator <id> -- <command...>`
  temporarily restores the recorded access modes, runs the command, and
  re-locks in a `finally` block even when the command fails;
- `python3 tools/proof_access.py unlock --reason <text> --operator <id>` is the
  explicit persistent unlock path and `relock` restores the default lock;
- before any permission is relaxed, the tool automatically appends a JSONL
  exposure record to `research/axis-a/proof-consultations.jsonl` with UTC
  timestamp, current git HEAD, reason, operator, root and paths opened, the
  command when present, and `human_proof_access: true`. No proof file content
  is written to the record. If the record cannot be written, the tool fails
  closed and does not unlock. Missing reason or operator refuses.

`status` reports the lock state and metadata counts without reading proof
content. Lock state/manifest lives in `.bench/proof-access-state.json`
(git-ignored). No unlock was performed while establishing this enforcement, so
`research/axis-a/proof-consultations.jsonl` has zero exposure records.

Limits recorded honestly: this is owner-level filesystem permission, not an
OS-level mandatory access control. A deliberate `chmod` back, root, another
user with ownership, a copy outside the locked roots, or the s2n-bignum git
object database is not prevented by these modes; such an override must still be
treated as an explicit logged unlock under this decision. Two existing tools
that read or hash proof files (`tools/select_sealed_targets.py` and
`tools/dependency_closure.py` semantics digest) fail under the default lock by
design and require an explicit `proof_access.py unlock-run` adapter; their
failures are recorded in the XCII.684 receipt rather than silently disabling
the lock.

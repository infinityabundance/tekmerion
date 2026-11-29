# XLIV — EPI.03 applicability in the same graph, and EPI.06 as an enforceable gate

- **Date:** 2026-11-29
- **Branch:** `staging`
- **Scope:** `src/episteme/{import,provenance,applicability,evidence,lever}.rs`,
  `src/bin/{episteme_import,lever_contract}.rs`, `tests/{episteme_import,episteme_lever}.rs`,
  `tests/ix89/lever_report.sh`, `research/protocols/lever-contract-sub-p25519.json`,
  `research/evidence/historical.json`.
- **Result:** mechanisms are stored in the **same** append-only, content-addressed graph (schema
  **v3**); the expected-lever contract now *fails* a run instead of reporting around a missing
  mechanism. **16 + 9 new tests; 457 tests pass in total.**

## 1. EPI.03 — applicability, stored rather than described

`Mechanism` was already a typed value but lived nowhere. It is now a first-class archive item:

- `EvidenceStore` gains `mechanisms`, `append_mechanism`, `mechanism(&MechanismId)`, `mechanisms()`;
- the journal gains `JournalKind::Mechanism`, so a mechanism is hash-linked like a record;
- the archive format gains `"mechanisms"`, and **`EVIDENCE_SCHEMA_VERSION` moves 2 → 3**;
- a mechanism's identity is its **name**: appending it twice is refused, and re-importing a *changed*
  mechanism is `ImportError::Conflict`, never a silent rewrite. Renaming is a new identity.

Two mechanisms are registered, with the receipts' own conditions:

| mechanism | premises (count) | limits that matter most |
|---|---:|---|
| `BRIDGE_BORROW_FLAG_TAC` | 5 | chain-length independent, **not** limb-width independent (`XLI.0.2`); top-bit truncation only, so p384/p521 fall back; `ORELSE`-guarded; 2,798 reconciliation + 1,252 construction; closure beyond the four measured lemmas not charged (`XLI.0.3`) |
| `BRIDGE_SUB_RESIDUE_ALG_TAC` | 6 | single-discarded-top-bit masks only; still ends in `REAL_INTEGER_TAC`/`INT_ARITH_TAC`/`BOUNDER_TAC` (the human calls are 33,135 / 21,215 / 24,687 from `ix89-human-phases.json`; the **generated-side** split is not measured); 938,444 task-only, +12 over the ceiling |

This is the knowledge hierarchy's **Level 2/3** statement of each mechanism, not a claim that either is
general. A limitation is a statement about the recogniser, and it lives next to the mechanism.

The regenerated archive:

```
EPI_IMPORT_OK records=10 mechanisms=2 appended=10 mechanisms_appended=2 unresolved=1 head=306e3b867a054d66507c236a0dc9474e6c88bbf991d0bad72288faf0fcf5f6b2 archive=research/evidence/historical.json
```
second pass:
```
EPI_IMPORT_OK records=10 mechanisms=2 appended=0 mechanisms_appended=0 unresolved=1 head=306e3b867a054d66507c236a0dc9474e6c88bbf991d0bad72288faf0fcf5f6b2 archive=research/evidence/historical.json
```
`sha256 historical.json = 6efaa02a6479f1dc618589e03607021fe457b56dddb5aedb59569eeb357d5bb4`.

## 2. EPI.06 — the gate is now a contract, not a report

| previous behaviour | now |
|---|---|
| missing `borrow` / `modular-projection` → `not-used no-event`, passes | a declared minimum of 1 fire makes a missing event a **failure** |
| missing reason → synthetic `no-reason` | a skip with no reason is `EmptyReason`, and `no-reason` is never allowed |
| unknown `result=` → ordinary skip | the token becomes the skip reason, so it must be **declared** or it fails |
| report output could stand in for evidence | lines containing ` skipped=` / ` reasons=` are ignored by the parser |

The sealed contract is `research/protocols/lever-contract-sub-p25519.json`. `tests/ix89/lever_report.sh`
takes it as an optional second argument and runs `target/{debug,release}/lever_contract`; a missing
binary is a failure, not a silent skip.

### The discrepancy the contract exposes

`xl-borrow-certificate-shipped.md` §3 shows `LEVER borrow fired=1` and **no modular-projection line at
all**, while the residue close is the shipped route. That is exactly the case the old gate accepted.
The contract requires `modular-projection` **exactly once**, so this is now a hard failure until the
next phase run settles whether the report was generated before the `note ()` instrumentation or the
specialised route genuinely did not fire.

Enforcement, verbatim, on a fixture reconstructed from that report:

```
LEVER liveness fired=1 skipped=0 reasons=none
LEVER supersede fired=10 skipped=0 reasons=none
LEVER frame fired=17 skipped=0 reasons=none
LEVER aggregate cache fired=0 skipped=1 reasons=replaced-by-residue
LEVER carry certificate fired=0 skipped=1 reasons=replaced-by-residue
LEVER hoist fired=0 skipped=1 reasons=replaced-by-residue
LEVER selector fold fired=0 skipped=1 reasons=not-instrumented
LEVER borrow fired=1 skipped=0 reasons=none
LEVER modular-projection fired=0 skipped=1 reasons=not-used,no-event
LEVER_CONTRACT_FAIL modular-projection:missing
LEVER_REPORT_FAIL contract:rejected
```
exit 1.

With the event present, every expectation holds:

```
LEVER_CONTRACT liveness fires=1 skips=0 min=1 max=1
LEVER_CONTRACT frame fires=17 skips=0 min=17 max=none
LEVER_CONTRACT supersede fires=10 skips=0 min=1 max=none
LEVER_CONTRACT aggregate-cache fires=0 skips=1 min=0 max=0
LEVER_CONTRACT carry-certificate fires=0 skips=1 min=0 max=0
LEVER_CONTRACT hoist fires=0 skips=1 min=0 max=0
LEVER_CONTRACT selector-fold fires=0 skips=1 min=0 max=0
LEVER_CONTRACT borrow fires=1 skips=0 min=1 max=1
LEVER_CONTRACT modular-projection fires=1 skips=0 min=1 max=1
LEVER_CONTRACT_OK task=arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT
LEVER_REPORT_OK
```
exit 0.

One deliberate subtlety: `result=skipped` is *not* treated as a reason. It says only that the lever was
skipped; the reason must be stated separately, or the check fails.

## 3. Verification (verbatim)

```
$ cargo test --offline --test episteme_import
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test episteme_lever
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline
RC=0; 457 tests passed, 0 failed
cap.sh: group=526286 rc=0 sampled_group_peak_rss_kb=3553464 max_process_vmhwm_kb=703108
```

## 4. Not established

- No HOL Light proof was rebuilt. The contract is checked against fixtures reconstructed from the
  measured report; the next `run_gen.sh phase sub` must produce the real log, and the contract is
  expected to **fail** if `modular-projection` is still absent.
- The schema is v3; archives written under v2 are refused rather than reinterpreted. The archive here
  is regenerated from the receipts, not migrated.
- Applicability is recorded for two mechanisms only. The additive certificate is **not** registered: it
  has no measured result yet, and a mechanism record without a measurement would be a prediction
  wearing a mechanism's clothes.

## 5. Update appended 2026-11-29 (append-only; nothing above is edited)

The open question in §2 is settled by a real instrumented run (`xlix-add-generated-ledger.md` §3):
`LEVER borrow chain=4 limbs=4 result=checked`, `LEVER modular-projection limbs=4 k=255 mask_bits=63
result=checked`, and the sealed contract returns `LEVER_CONTRACT_OK` with exit 0. The missing line in
the `xl` report was **stale**, not a silent skip. The contract is retained unchanged: it now has one
real artefact that passes it, which is what makes it evidence rather than a report.

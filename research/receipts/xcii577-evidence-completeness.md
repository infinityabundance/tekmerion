# XCII.577 — Evidence-record completeness: fold the bound observations (T11.98.8)

- **Date:** 2026-12-13
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `bae412d`.
- **Scope:** reconcile the consolidated evidence-record completeness by running the
  canonical fold with the bound-observation layer folded in. Measure, do not
  hand-edit. This is an **evidence reconciliation**, not a theorem-closing,
  admission, or reproducibility claim.

## 0. Resource record

`free -g` before the fold: `Mem: total 125, used 33, free 77, buff/cache 14,
available 91` — above the 24 GB floor. Every cargo/proof-adjacent command ran
through `tools/cap.sh 8G`, one process at a time. No HOL Light capture was run.

## 1. A pre-existing blocker, found by measurement

The literal production command refused before writing:

```text
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py \
    --bound-observations research/axis-a/observations
refusing: engine binding is not fresh: audit engine_sha256=ebc4a97aaee736bc0910b4b43e30943cb5b1e9638a9a0f461ef48514d6f5bfe5 is stale (current 3452b0ab12ec2af148537293eea035c8149b217bac30e45aad9163d4443a4cb1)
```

This is the same class of blocker recorded in `xcii559-demont-admission.md` §5:
a later commit re-minted the freeze (commit `4028988`, "select, freeze and run
population 3"), changing `engine_binaries` in `research/sealed/frozen.json`, while
`research/receipts/xcii329-accepted-identity-audit.json` still binds the previous
engine `ebc4a97a…`. The freshness gate is **not relaxed**.

Regenerating the committed audit is outside this task's write scope. Following the
established pattern (`xcii523`, `xcii559`), the production resolver was re-run to a
scratch path and the fold was run against that derived audit:

```text
$ tools/cap.sh 8G -- python3 tools/current_evidence.py --out /tmp/xcii577-backup/xcii329-fresh.json
BASE_ROWS 260
EVENTS_APPLIED 146
REJECTIONS 0
ACCEPTED_TASKS 260
RESOLVED_IDENTITIES 260
MISSING 0
ledger_sha256 b592a54c5af1150855c933ca2a37bcf8fe7ba1be2c26ca76eb605594fd040f6f
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 3452b0ab12ec2af148537293eea035c8149b217bac30e45aad9163d4443a4cb1
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
```

The derived audit differs from the committed one in **exactly one field**, and all
260 task identities are identical:

```text
top-level field changes:
  engine_sha256: 'ebc4a97aaee736bc0910b4b43e30943cb5b1e9638a9a0f461ef48514d6f5bfe5' -> '3452b0ab12ec2af148537293eea035c8149b217bac30e45aad9163d4443a4cb1'
tasks identical: True
```

So the re-audit is a mechanical engine rebind following the recorded freeze
re-mint; it adds no evidence and changes no task answer. **Follow-up:** regenerate
`research/receipts/xcii329-accepted-identity-audit.json` in place
(`python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json`)
so the literal production command reproduces; that write is outside this task's
scope. Until then the once-only `--audit /tmp/.../xcii329-fresh.json` is required.

## 2. The fold (verbatim)

```text
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py \
    --audit /tmp/xcii577-backup/xcii329-fresh.json \
    --bound-observations research/axis-a/observations
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 260
observation_denominator 227 admitted, 33 refused, of 260 (benchmark 227/260, extra 0/0)
current_emission_rows 260
policy_differences 214 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=260 no=0 unknown=0
valid_proof: yes=260 no=0 unknown=0
currently_reproducible: yes=0 no=46 unknown=214
dependency_closed: yes=260 no=0 unknown=0
artifact_bound: yes=260 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=215
statement_bound: yes=260 no=0 unknown=0
revoked: yes=0 no=260 unknown=0
currently_admissible: yes=260 no=0 unknown=0
evidence_key: available=227 unavailable=33
proof_key: available=227 unavailable=33
construction_key: available=227 unavailable=33
observation_key: available=227 unavailable=33
collection_key: unknown reason=unavailable-observation-key n=260 type=ordered-log
evidence_key_admitted 227 refused 33
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 15 transplanted 44 sets_equal=False subset_of_transplanted=True
bound_observations: used=227 unavailable=0 current_artifact_superseded=31
freeze_authenticity: no
bindings: statement=260/260 executable=260/260 certificate=245/260 semantics=260/260 dependencies=260/260 target_manifest=260/260 kernel=227/260 engine=227/260 configuration=227/260 ledger=260/260 observation=260/260 transcript=227/260 verdict=260/260
```

`bound_observations unavailable=0`: every bound observation re-hashed and its keys
reproduced, so none was dropped. The 33 refusals are the pre-existing recorded
capture refusals (`refusal.json`, no `observation.json`), not fold losses.

## 3. Before / after completeness summary (verbatim)

**Before** (`research/axis-a/evidence-record-completeness.json` at `bae412d`):

```json
{
  "class_counts": {
    "permanently-unrecorded": 231,
    "policy-superseded": 15,
    "recoverable-from-stored-bytes": 32
  },
  "components": 17,
  "fully_complete_rows": 223,
  "gap_counts_by_component": {
    "artifact": 0,
    "certificate": 19,
    "configuration": 37,
    "construction_key": 37,
    "dependencies": 0,
    "engine": 37,
    "kernel": 37,
    "ledger": 0,
    "observation": 0,
    "observation_key": 37,
    "proof_key": 37,
    "semantics": 0,
    "statement": 0,
    "target_manifest": 0,
    "task": 0,
    "transcript": 37,
    "verdict": 0
  },
  "gap_rows": 37,
  "gap_rows_by_schedule_batch": {
    "1": 15,
    "2": 22
  },
  "gaps": 278,
  "rows": 260
}
```

**After** (`python3 tools/dependency_closure.py --audit`):

```json
{
  "class_counts": {
    "permanently-unrecorded": 231,
    "policy-superseded": 15,
    "recoverable-from-stored-bytes": 0
  },
  "components": 17,
  "fully_complete_rows": 227,
  "gap_counts_by_component": {
    "artifact": 0,
    "certificate": 15,
    "configuration": 33,
    "construction_key": 33,
    "dependencies": 0,
    "engine": 33,
    "kernel": 33,
    "ledger": 0,
    "observation": 0,
    "observation_key": 33,
    "proof_key": 33,
    "semantics": 0,
    "statement": 0,
    "target_manifest": 0,
    "task": 0,
    "transcript": 33,
    "verdict": 0
  },
  "gap_rows": 33,
  "gap_rows_by_schedule_batch": {
    "1": 15,
    "2": 18
  },
  "gaps": 246,
  "rows": 260
}
```

Net change: **fully complete 223 → 227, gap rows 37 → 33, gaps 278 → 246,
recoverable-from-stored-bytes 32 → 0.** Each of the four closed rows recovered
eight cells (its seven bound components plus its certificate): 4 × 8 = 32.

### Gap-plan diff

`gap_plan` falls from 37 to 33 entries. The four entries removed are exactly:

```text
CLOSED arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
       -> certificate,configuration,construction_key,engine,kernel,observation_key,proof_key,transcript
CLOSED arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT
       -> certificate,configuration,construction_key,engine,kernel,observation_key,proof_key,transcript
CLOSED arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT
       -> certificate,configuration,construction_key,engine,kernel,observation_key,proof_key,transcript
CLOSED x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT
       -> certificate,configuration,construction_key,engine,kernel,observation_key,proof_key,transcript
```

No remaining row's component set or classification changed (checked per task).

## 4. The four Montgomery rows (component status)

All four now carry a complete component set and all three keys, and each row's
`proof_key` / `construction_key` / `observation_key` equals the corresponding
`K_proof` / `K_construction` / `K_observation` in its `observation.json`
(verified `keys_match=True` for all four):

| task | kernel | engine | configuration | certificate | transcript | proof_key | construction_key | observation_key |
|---|---|---|---|---|---|---|---|---|
| `arm.bignum_demont_p256` | `102e5c21…` | `08fe44da…` | `bf2de2e2…` | `f9e95c24…` | `353f9e84…` | `29fab678…` | `a351d94a…` | `1e7014cb…` |
| `arm.bignum_demont_sm2` | `47fc7790…` | `71706ad9…` | `bf2de2e2…` | `43e574f7…` | `e4901399…` | `638cd1c1…` | `c1a2c013…` | `a53aeebb…` |
| `arm.bignum_demont_p521` | `0093ba85…` | `92e9d86b…` | `bf2de2e2…` | `eb8d0c4e…` | `98a79215…` | `84d7df65…` | `f39cf39e…` | `3e2c4354…` |
| `x86.bignum_demont_p256_alt` | `87e64010…` | `ac0b3b1e…` | `4df36f59…` | `bd4904ba…` | `7cbb3e39…` | `4b74ce15…` | `0e075408…` | `78017b88…` |

The certificate component is the current-emission census answer
(`matches=yes`, `emitted_sha256 == audit_sha256`), which is exactly the bound
observation's `answer.fed` digest — so the shared-component check passed and the
observation was used rather than rejected.

## 5. Non-regression checks

**Brief command (authoritative defaults to the same table):**

```text
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 260
dimensions_checked 2340
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

**Meaningful check against the pre-fold committed table:**

```text
$ python3 tools/evidence_dimensions.py \
    --authoritative-dimensions /tmp/xcii577-backup/evidence-dimensions.csv \
    --check-dimensions research/axis-a/evidence-dimensions.csv
... 214 policy-difference lines, every one:
    currently_reproducible yes->unknown policy=emission-census-v1 regression=False
rows 260
dimensions_checked 2340
policy_differences_recorded 214
allowed_transitions 0
policy_regressions 0
```

**Strict admission (before → after, identical; no admitted row lost):**

```text
before: observations 260 / admitted 227 / refused 33
        denominator 227 admitted, 33 refused, of 260 (benchmark 227/260, extra 0/0)
after:  observations 260 / admitted 227 / refused 33
        denominator 227 admitted, 33 refused, of 260 (benchmark 227/260, extra 0/0)
```

The only dimension that moved is `currently_reproducible` (214 `yes` → `unknown`).
This is the current-freshness cell, and it moved because the emitter **source**
tree has changed since the census was recorded:
`emitter_source_sha256` recorded `fd0a403f…`, current `3a5cfec5…`
(`stale-emitter-source`). The tool's policy classifies every one of these as
`regression=False`, so `policy_regressions 0`; `currently_admissible` holds at
260/260. The live engine binaries also no longer match the freeze
(`freeze_authenticity: no`; recorded `9416aa43…`/`75bd01f2…`, actual
`f9c83d55…`/`b8522467…`) — a pre-existing, separately-reported drift that does not
touch the completeness reconciliation. Refreshing the emission census (which would
restore `yes`) is outside this task's scope.

## 6. Tests (verbatim)

```text
$ tools/cap.sh 8G -- cargo test --offline --test evidence_lifecycle
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.19s

$ tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

$ tools/cap.sh 8G -- cargo test --offline --test admissibility_guard
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ python3 -m unittest tests.test_dependency_closure
Ran 10 tests in 0.924s
OK
```

`tests/test_dependency_closure.py` pinned the pre-reconciliation counts. The
reconciliation legitimately changes them, so exactly those constants were updated
to the newly measured values (every assertion remains an exact equality, none
weakened):

| assertion | old | new |
|---|---|---|
| `len(gap_records)` | 278 | 246 |
| `stats["gap_rows"]` | 37 | 33 |
| `class_counts[recoverable]` | 32 | 0 |
| recoverable task set | the four Montgomery tasks | empty set |
| `len(certificate_gaps)` | 19 | 15 |
| certificate gaps that are recoverable | 4 | 0 |

`class_counts[permanently-unrecorded]` (231) and `class_counts[policy-superseded]`
(15) are unchanged. The now-false comments were corrected to match.

Two closely-related tests were also run and pass:

```text
$ tools/cap.sh 8G -- cargo test --offline --test evidence_key
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s

$ python3 -m unittest tests.test_evidence_source_identity
Ran 7 tests in 0.029s
OK
```

## 7. Which gaps remain, and why they are genuinely unrecoverable

The 33 remaining gap rows are the **recorded capture refusals**. Each has a
`refusal.json` and **no** `observation.json` (verified: 33/33 have a refusal
record, 0/33 have an observation record), so no stored bytes exist to supply the
kernel / engine / configuration / transcript / key components. All their gap cells
are `permanently-unrecorded` (231 cells), except the 15 that also carry a
`policy-superseded` certificate (15 cells) where a current-emission census row
supersedes an unreproduced audit answer (`→ 246` cells total).

Batch 1 — 15 rows, `+cert-policy` (bound components permanent; certificate
policy-superseded):

```text
arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT
arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT
arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT
arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT
arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT
arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT
arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT
arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT
arm.word_negmodinv.WORD_NEGMODINV_CORRECT
x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT
x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT
x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT
x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT
x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT
x86.word_negmodinv.WORD_NEGMODINV_CORRECT
```

Batch 2 — 18 rows, `bound-only` (seven bound components permanent; certificate
already closed):

```text
arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT
arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT
arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT
arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT
arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT
arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT
arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT
arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT
arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT
arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT
x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT
x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT
x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT
x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT
x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT
x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT
x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT
x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT
```

These cannot be recovered from bytes the repository holds: the capture was
refused (e.g. a target-local lemma/tactic the harness is forbidden to import), so
there is no bound observation, no captured transcript, and no `run/` directory.
They stay named, classified gaps; nothing was fabricated.

## 8. Files changed

- `research/axis-a/evidence-dimensions.csv` (via `evidence_dimensions.py`; only
  the `currently_reproducible` freshness cells moved, 214 rows)
- `research/axis-a/evidence-keys.csv` (via `evidence_dimensions.py`; exactly the
  four Montgomery rows)
- `research/axis-a/evidence-record-completeness.{csv,md,json}` (via
  `dependency_closure.py --audit`)
- `tests/test_dependency_closure.py` (the six pinned constants above only)
- `research/receipts/xcii577-evidence-completeness.md` (this receipt)

The committed audit `research/receipts/xcii329-accepted-identity-audit.json`,
`research/sealed/`, `coverage.csv`, `.bench/**`, `src/` and `proofs/` were not
modified. The pre-existing working-tree edit to
`research/receipts/xcii576-p384-witness.md` was not touched.

## 9. Boundary

This establishes that each accepted row with a valid bound observation now carries
its kernel, engine, configuration, transcript and certificate components and the
three reproduced keys, and that the completeness gap fell from 278 to 246 with the
remaining 33 rows named and classified. It does **not** establish that the 33
refused tasks are provable, that any proof or kernel verdict changed, or that the
emission census is fresh (it is not: the emitter source drifted after the census).
No mathematical closure is claimed.

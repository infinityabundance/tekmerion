# XCII.285 — route and provenance census of the generated answers

Measurement only. This receipt records where the accepted answers were
*constructed* and how the emitter *routed* them. It proves no target, runs no
HOL, and changes no answer or coverage.

## Scope and invariants

- Input: `research/axis-a/coverage.csv` (CRLF; read with Python `csv`/`newline=''`).
- `research/axis-a/coverage.csv` is **untouched** by this census.
- Coverage is unchanged at **254/898** accepted (arm 120, x86 134).
- Construction split of the accepted corpus: **210 generated**, **44 transplanted**.
- Census artefact: `research/axis-a/route-census.json` (sha256 `677972aa1bf2d079ba11d8d049bdfe01da1f3b1733dddfc8a6dfc874c3a85cb1`).
- Source commit at generation: `457be7c3f865b477c0c98f5985d643bd9795853a`.
- No target was proved. A construction route is not a proof.

## Method

1. Read the 254 `official_accepted` rows and sort by task id.
2. For each **generated** row, run the emitter once, sequentially (never two
   processes at a time), with a 120 s per-task timeout, capturing stdout and
   stderr verbatim. Exact command template (arch-appropriate binary; see the
   binary note below):

   ```
   target/release/emit     --task <task> --mode answer --out /tmp/census/<run>/<i>.tactic --certificates-out /tmp/census/<run>/<i>.json
   target/release/emit_x86 --task <task> --mode answer --out /tmp/census/<run>/<i>.tactic --certificates-out /tmp/census/<run>/<i>.json
   ```

3. For each **transplanted** row, do **not** run the emitter: the emitter is
   not the construction mechanism for these. They are recorded as
   `construction=transplanted` with no route and no emitter invocation.
4. Aggregate deterministically (every key sorted; records sorted by task id).
5. Run the census twice and `cmp` the two JSON files (see Determinism).

Each run removes the per-task output paths before invoking the emitter, so a
stale ledger from an earlier probe can never be mistaken for a fresh write.

### Emitter binary note (brief correction)

The brief described a single `target/release/emit` that dispatches on the task
arch prefix. It does not: `src/bin/emit.rs` calls `run_arm`, and x86 has a
separate `src/bin/emit_x86.rs` calling `run_x86`. Verified directly —
`emit --task x86.bignum_add...` returns `not an ARM bignum task id`. This
census therefore invokes `emit` for arm tasks and `emit_x86` for x86 tasks.
This is a dispatch correction, not an emitter regression: both binaries build
from the same commit and the non-held-out accepted x86 tasks emit under
`emit_x86`.

The binary was older than HEAD and was rebuilt under the mandatory cap:

```
$ tools/cap.sh --timeout 1200 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 15.55s
cap.sh: group=2794195 rc=0 sampled_group_peak_rss_kb=2775056 max_process_vmhwm_kb=1942996
```

`free -g` before the run: total 125 GiB, available 78 GiB (> 3 x 12 GiB cap).
Emitted-artefact scratch lives under `/tmp/census/`; nothing is committed to
the repository except the JSON and this receipt.

## Aggregate totals

### By architecture and construction

| arch | generated | transplanted | total accepted |
|------|-----------|--------------|----------------|
| arm | 98 | 22 | 120 |
| x86 | 112 | 22 | 134 |

### By operation (accepted rows)

| op | accepted |
|----|----------|
| add | 15 |
| bigendian | 12 |
| bitsize | 2 |
| cld | 2 |
| clz | 2 |
| copy | 2 |
| ctd | 2 |
| ctz | 2 |
| digit | 2 |
| digitsize | 2 |
| double | 12 |
| eq | 2 |
| even | 2 |
| fromlebytes | 2 |
| ge | 3 |
| gt | 3 |
| half | 10 |
| iszero | 2 |
| le | 3 |
| littleendian | 12 |
| lt | 3 |
| madd | 1 |
| mod | 8 |
| modadd | 2 |
| moddouble | 2 |
| modoptneg | 2 |
| modsub | 2 |
| montmul | 13 |
| montsqr | 9 |
| mul | 13 |
| mux | 6 |
| neg | 12 |
| nonzero | 6 |
| odd | 2 |
| of | 2 |
| optadd | 2 |
| optneg | 8 |
| optsub | 2 |
| pow2 | 2 |
| shl | 2 |
| shr | 2 |
| sqr | 13 |
| sub | 15 |
| tolebytes | 2 |
| triple | 15 |
| word | 14 |

## Routes

Route tokens are parsed verbatim from `ROUTE_REASON reason=<name>` lines on
emitter stdout ('form=<token>' captured where present).

- Generated tasks that emitted: **176**.
- Emitted tasks with at least one route token: **123**.
- Emitted tasks with no route token: **53**.
- Full token multiset: **318** occurrences over **36** distinct tokens.

### Last `reason=` per task

| route (last reason) | tasks |
|---------------------|-------|
| `byte-order` | 28 |
| `compare-close` | 14 |
| `scan-witness` | 12 |
| `word-functional` | 12 |
| `fixed-width` | 8 |
| `variable-arith-close` | 8 |
| `arith-close` | 6 |
| `mulx-dual-carry` | 6 |
| `mod-condsub` | 4 |
| `mod-condsub-x86` | 4 |
| `parity-close` | 4 |
| `zero-test-close` | 4 |
| `copy-close` | 2 |
| `digit-close` | 2 |
| `from-word-close` | 2 |
| `optadd-close` | 2 |
| `pow2-close` | 2 |
| `select-close` | 2 |
| `madd-close` | 1 |
| **total routed** | **123** |

### Full route-token multiset

| route token | occurrences |
|-------------|-------------|
| `candidate` | 48 |
| `phase-detail` | 46 |
| `byte-order` | 28 |
| `lowering-step` | 15 |
| `multitail-exits` | 15 |
| `principal-loop` | 15 |
| `variable-arith` | 15 |
| `compare-close` | 14 |
| `scan-witness` | 12 |
| `word-functional` | 12 |
| `fixed-width` | 8 |
| `variable-arith-close` | 8 |
| `arith-close` | 6 |
| `mulx-dual-carry` | 6 |
| `verify-region` | 6 |
| `discovered-invariant` | 4 |
| `lowering` | 4 |
| `mod-condsub` | 4 |
| `mod-condsub-x86` | 4 |
| `parity-close` | 4 |
| `per-iteration` | 4 |
| `residual` | 4 |
| `shift-assembled` | 4 |
| `shift-close` | 4 |
| `shift-small-shape` | 4 |
| `telescope` | 4 |
| `zero-test-close` | 4 |
| `arith-close-sub` | 2 |
| `copy-close` | 2 |
| `digit-close` | 2 |
| `from-word-close` | 2 |
| `optadd-close` | 2 |
| `pow2-close` | 2 |
| `select-close` | 2 |
| `madd-answer` | 1 |
| `madd-close` | 1 |
| **total** | **318** |

## Ledger provenance

Counts are over the certificate-ledger records written for the emitted
generated tasks: **179** records from **176** emitted tasks (one task,
`arm.bignum_madd.BIGNUM_MADD_CORRECT`, carries four obligation records).

| ledger provenance | records |
|-------------------|---------|
| `discovered` | 1 |
| `certified-template` | 177 |
| `template-with-discovered-ghost` | 1 |
| `templated` | 0 |
| `unknown` | 0 |
| **total** | **179** |

The emitter's canonical token is `template-with-discovered-ghost`
(`src/tools/certificate.rs::Provenance::token`); the brief's
`templated-with-discovered-ghost` is a variant spelling. This table uses the
token the emitter actually emits.

**Scope of `templated 0`.** This table counts only the certificate-ledger records
written by the emitter for these 176 tasks (non-strict, `adjudication: not-run`).
It is **not** a task-level construction census. `x86.bignum_muladd10` was
accepted after this census and is absent from its 254 records; the separate
XCII.323 strict dry-run ledger for that target reads `certified-template 2 /
templated 4` as written and `certified-template 1 / templated 5` after the
XCII.333 correction (`research/receipts/xcii323-strict-dryrun.md` §10). The two
populations are disjoint and must not be added; the reconciliation is in
`research/receipts/xcii364-intake-execution.md` §1.1.

## Route-derived provenance split (proxy)

Proxy rule, applied per generated task: `discovered` if any route-token
`reason` is one of `discovered-invariant`, `telescope`, `per-iteration`,
`candidate`, `residual`, `lowering`, `partial-candidate`; otherwise
`certified-template`. Tasks that did not emit are surfaced as `not-emitted`
rather than silently absorbed into `certified-template`.

| route-derived class | tasks |
|---------------------|-------|
| `discovered` | 4 |
| `certified-template` | 172 |
| `not-emitted` | 34 |
| **total generated** | **210** |

The `discovered` tasks are:

- `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT`
- `arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT`
- `x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT`
- `x86.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT`

**Proxy caveat.** This is a route-token proxy, not proof-theoretic provenance.
It says only that the emitter's route log carried a discovery-flavoured token;
it does not establish that the answer was discovered rather than instantiated,
and it is not a proof that any answer is correct.

## Failures (integrity failures, surfaced verbatim)

**34 of 210** generated tasks failed to emit (`rc != 0`). All are the
emitter's deliberate held-out contamination guard, not crashes:

| held-out marker | tasks |
|-----------------|-------|
| `25519` | 8 |
| `p256k1` | 13 |
| `sm2` | 13 |

Full list:

- `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` — rc=1 — `refused: held-out marker "25519" in task "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT"`
- `arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT"`
- `arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT"`
- `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` — rc=1 — `refused: held-out marker "25519" in task "arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT"`
- `arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT"`
- `arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT"`
- `arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT"`
- `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT"`
- `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` — rc=1 — `refused: held-out marker "25519" in task "arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT"`
- `arm.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "arm.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT"`
- `arm.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "arm.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT"`
- `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` — rc=1 — `refused: held-out marker "25519" in task "arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT"`
- `arm.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "arm.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT"`
- `arm.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "arm.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT"`
- `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT"`
- `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT"`
- `x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` — rc=1 — `refused: held-out marker "25519" in task "x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT"`
- `x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT"`
- `x86.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "x86.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT"`
- `x86.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` — rc=1 — `refused: held-out marker "25519" in task "x86.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT"`
- `x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT"`
- `x86.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "x86.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT"`
- `x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT"`
- `x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT"`
- `x86.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` — rc=1 — `refused: held-out marker "25519" in task "x86.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT"`
- `x86.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "x86.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT"`
- `x86.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "x86.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT"`
- `x86.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` — rc=1 — `refused: held-out marker "25519" in task "x86.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT"`
- `x86.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "x86.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT"`
- `x86.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "x86.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT"`
- `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT"`
- `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` — rc=1 — `refused: held-out marker "p256k1" in task "x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT"`
- `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT"`
- `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` — rc=1 — `refused: held-out marker "sm2" in task "x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT"`

No emitted tactic contained `unknown operation` (checked byte-wise on every
tactic file).

## Determinism

Two independent runs produced byte-identical JSON:

```
$ python3 /tmp/census/census.py run1 /tmp/census/route-census.run1.json
run=run1 out=/tmp/census/route-census.run1.json records=254 generated=210 failures=34 total_emit_s=35.50
$ python3 /tmp/census/census.py run2 /tmp/census/route-census.run2.json
run=run2 out=/tmp/census/route-census.run2.json records=254 generated=210 failures=34 total_emit_s=35.19
$ cmp /tmp/census/route-census.run1.json /tmp/census/route-census.run2.json && echo CMP_OK_IDENTICAL
CMP_OK_IDENTICAL
$ sha256sum /tmp/census/route-census.run1.json /tmp/census/route-census.run2.json
677972aa1bf2d079ba11d8d049bdfe01da1f3b1733dddfc8a6dfc874c3a85cb1  /tmp/census/route-census.run1.json
677972aa1bf2d079ba11d8d049bdfe01da1f3b1733dddfc8a6dfc874c3a85cb1  /tmp/census/route-census.run2.json
```

Both files have sha256 `677972aa1bf2d079ba11d8d049bdfe01da1f3b1733dddfc8a6dfc874c3a85cb1`.

The JSON contains no timestamps and no elapsed-time fields; elapsed time is
recorded only in the scratch `elapsed.tsv` files. Each run took about 35 s of
emitter wall time in total.

## What this does not claim

- No target was proved; no proof was checked; no HOL was run.
- A generated route is not a proof of the corresponding answer.
- Coverage is unchanged at **254/898**; `research/axis-a/coverage.csv` was not
  modified by this task.
- Transplanted answers were not routed by the emitter and are recorded as such.

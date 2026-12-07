# XCII.294 — Re-emission check for the held-out-family accepted answers

Brief: **T11.50.5.2**. Repository: `Tekmerion`, branch `staging`, engine HEAD
`bb08c2a` ("XCII.293: re-freeze the sealed engine after the x86 role changes").

This receipt records a **read-only reproducibility check over the frozen
emitter**. It is not a new run of the evaluator, not a proof, and not a
Sealed-track result.

## Scope (read first)

XCII.285's census found that 34 of the 210 `generated` `official_accepted`
rows are refused by the default `Develop` guard because their task ids carry
the held-out markers `25519`, `p256k1` or `sm2`. Those 34 answers were
produced in authorised evaluation sessions whose ids are listed in committed
`spent` manifests. This task asks one question only:

> Under the authorised audit path `--spent --spent-manifest <path>`, does the
> current frozen emitter re-emit the same answer bytes for all 34?

**This is reproducibility under an authorised spent manifest. It adds no new
coverage, proves nothing new, and is not a Sealed-track result.** Coverage is
unchanged at **254 / 898**. The 34 rows were already counted as accepted; this
check neither creates nor removes any accepted row.

## Method

1. From `research/axis-a/coverage.csv` (CRLF, parsed with `newline=''`), select
   rows with `status == official_accepted`, `construction` starting with
   `generated:`, and a task id containing `25519`, `p256k1` or `sm2`. This
   yields exactly **34** tasks (16 `arm`, 18 `x86`).
2. Build a task→manifest map by scanning every `research/protocols/*.json`,
   `research/receipts/*spent*.json`, and `research/*spent*.json` that carries a
   `spent` object. A task may appear in more than one manifest; all matches are
   recorded. The **primary** manifest for a task is the first match (path order)
   whose `decision` mentions the task's op family (`add`/`sub`/`neg`/
   `double`-`doubling`/`half`-`halving`/`triple`-`tripling`), falling back to the
   first match if none does. Every chosen primary lists the task, so the guard
   admits it.
3. Rebuild the release emitter if stale. The working tree had no source newer
   than the binaries; `cargo build --release --offline` reported
   `Finished ... in 0.01s`, i.e. no recompilation. The build was run through the
   mandatory cap:

   ```
   tools/cap.sh --timeout 1800 12G -- cargo build --release --offline
   cap.sh: group=3190614 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
   ```

   `free -g` before the run: total 125, used 45, free 49, buff/cache 30,
   **available 79 GiB** (≥ 3 × 12 GiB cap). Disk: 138 GiB free on the project
   volume.
4. Run one emitter at a time, sequentially, `timeout=120` each, with the
   arch-appropriate binary:

   ```
   target/release/emit      --task <task> --spent --spent-manifest <path> \
       --mode answer --out /tmp/heldout/<i>.tactic --certificates-out /tmp/heldout/<i>.json   # arm
   target/release/emit_x86  --task <task> --spent --spent-manifest <path> \
       --mode answer --out /tmp/heldout/<i>.tactic --certificates-out /tmp/heldout/<i>.json   # x86
   ```

   For each task we record rc, whether the tactic file was written, its byte
   length and sha256, whether `unknown operation` appears, and the last stderr
   line. No two emitter processes were run concurrently.
5. Compare each re-emitted sha256 against deterministic answer artefacts keyed
   by the full task id. Two directories cover all 34:
   `.bench/xcii33/nonregress/<task>.answer.txt` (primary) and
   `.bench/ledger-gen46/emit/<task>.txt` (cross-check). Both give byte-identical
   bytes for all 34 under the current emitter. `.bench` files were read only;
   none were copied or committed.

Machine-readable result: `research/axis-a/heldout-reemission.json`
(deterministic: `sort_keys=True, indent=2`, trailing newline, no timestamps).
Driver scratch lived under `/tmp/heldout/` and is not committed.

## Task → manifest map

Primary manifest per task (all matches are in the JSON). Note: the ten
half/triple tasks are covered only by `research/telos032-heldout-spent.json`,
which lives at the research root rather than under `research/protocols/` or
`research/receipts/`; it is a spent manifest (its `decision` cites
`research/receipts/telos032-heldout-scope.md`) and is required for those ids.
Without it they would be `not-covered`.

| task | arch | primary manifest | also lists |
|---|---|---|---|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | arm | `research/receipts/spent-r4-arm.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | arm | `research/receipts/spent-r4-arm.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | arm | `research/receipts/spent-r4-arm.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | arm | `research/protocols/xcii1-arm-doubling-spent.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | arm | `research/protocols/xcii1-arm-doubling-spent.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | arm | `research/protocols/xcii1-arm-doubling-spent.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | arm | `research/telos032-heldout-spent.json` | — |
| `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | arm | `research/telos032-heldout-spent.json` | — |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | arm | `research/receipts/spent-r4-arm.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | arm | `research/receipts/spent-r4-arm.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | arm | `research/receipts/spent-r4-arm.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | arm | `research/receipts/spent-r4-arm.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | arm | `research/receipts/spent-r4-arm.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | arm | `research/receipts/spent-r4-arm.json` | `xcii1-official-eval-spent.json` |
| `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | arm | `research/telos032-heldout-spent.json` | — |
| `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | arm | `research/telos032-heldout-spent.json` | — |
| `x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-unify-spent.json` |
| `x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-unify-spent.json` |
| `x86.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-unify-spent.json` |
| `x86.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-x86-spent.json` |
| `x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-x86-spent.json` |
| `x86.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-x86-spent.json` |
| `x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | x86 | `research/telos032-heldout-spent.json` | — |
| `x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | x86 | `research/telos032-heldout-spent.json` | — |
| `x86.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-unify-spent.json` |
| `x86.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-unify-spent.json` |
| `x86.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-unify-spent.json` |
| `x86.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-unify-spent.json` |
| `x86.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-unify-spent.json` |
| `x86.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | x86 | `research/protocols/xcii1-official-eval-spent.json` | `xcii1-unify-spent.json` |
| `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | x86 | `research/telos032-heldout-spent.json` | — |
| `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` | x86 | `research/telos032-heldout-spent.json` | — |
| `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | x86 | `research/telos032-heldout-spent.json` | — |
| `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | x86 | `research/telos032-heldout-spent.json` | — |

Primary-manifest usage: `spent-r4-arm` 9, `xcii1-official-eval-spent` 12,
`xcii1-arm-doubling-spent` 3, `telos032-heldout-spent` 10. (`xcii1-unify-spent`
and `xcii1-x86-spent` also list ids but are never selected as primary because
`xcii1-official-eval-spent` sorts first and mentions the `doubling` family.)

## Per-class totals

| class | count |
|---|---|
| `re-emitted-identical` | 34 |
| `re-emitted` | 0 |
| `not-covered` | 0 |
| `refused` | 0 |
| `error` | 0 |
| **total** | **34** |

All 34 produced a tactic (`rc=0`, non-empty file), no `unknown operation`
appeared, stderr was empty, and every emitted sha256 equalled both the
`.bench/xcii33/nonregress` artefact and the `.bench/ledger-gen46/emit` artefact
for the same task id. The certificate ledger written by `--certificates-out`
recorded the same `artifact_digest` as the tactic sha256 in every case.

First four rows (rc, bytes, full sha256):

```
rc=0 bytes=178827 sha256=990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1  arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT
rc=0 bytes=379767 sha256=71277db003d9e76f9747dc21478470233d2ca07697d9e7f64d2a5e22adebf8eb  arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT
rc=0 bytes=379756 sha256=86200c863d1282b366fc3e959efce991c024820dbde05e323a8a422a082e02db  arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT
rc=0 bytes=178765 sha256=e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b  arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT
```

(Full 64-hex digests for all 34 are in the JSON.)

## Failure / not-covered list

**None.** No task was refused, errored, timed out, or left `not-covered`. There
is no missing manifest: all 34 ids are listed by at least one committed spent
manifest, including the ten half/triple ids covered by
`research/telos032-heldout-spent.json`.

## Determinism check

The JSON emission was run twice from scratch (68 sequential emitter
invocations in total) and the two outputs compared byte-for-byte:

```
$ cmp /tmp/heldout/run1.json /tmp/heldout/run2.json
CMP: IDENTICAL
sha256  bbe5af3d219c9576c9533d4c577d08b78a1fd0a86881b9c11c2c4af5a1f0d438  /tmp/heldout/run1.json
sha256  bbe5af3d219c9576c9533d4c577d08b78a1fd0a86881b9c11c2c4af5a1f0d438  /tmp/heldout/run2.json
```

The emitter itself is also byte-stable: a direct re-run of one task produced an
identical tactic (`cmp` clean).

## What this does and does not establish

- **Does:** under an authorised `--spent --spent-manifest` path, the frozen
  HEAD emitter reproduces the exact 34 held-out-family accepted answer bytes,
  matching artefacts already on disk, deterministically.
- **Does not:** add coverage (stays **254 / 898**), prove any new theorem,
  relax the default `Develop` guard, or constitute a Sealed-track result. The
  held-out markers remain refused unless an authorised manifest lists the id;
  this check exercised only ids already authorised by committed manifests.

Untouched verified: `research/axis-a/coverage.csv` and the
`structure-dispatch*-sealed-manifest.json` files show no diff in `git status`.

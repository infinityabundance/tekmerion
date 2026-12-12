# XCII.527 — sealed population 2 run: benchmark-dataset queries, jail run, typed refusals

Date: 2026-12-12
Repository branch: `staging` (not switched)
Host: `linux` (125 GiB RAM; 52 GiB available before the runs)

This receipt resolves the XCII.526 query blocker and runs the 35-target fresh
population under the sealed jail. It records a new, **explicit and recorded**
query source from the benchmark dataset `.bench/problems.json`, then the full
per-target outcome and typed-refusal table.

**Result in one line:** 35/35 queries are extracted from the benchmark dataset
field `problems.json#query`; the harness manifest is
`6d345fab10b63ec9092a089fcb64b6db2462663258aa887c8a76ebdc3ad48919` (reproduced
twice); the jail run gives **0 proved / 35 refused / 0 crashed**. The refusals
split into 18 registry, 1 close, 3 structure, and 13 unclassified — of which
**9 are the in-repo emitter's held-out-marker guard**, not a structural
evaluation. This is not a strict-blind population and no theorem is claimed.

## 1. Scope and inputs

- `research/sealed/population2/targets.json` — the 35-target selection from
  XCII.526 (18 ARM + 17 x86, 7 ops); SHA-256
  `46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016`.
  Unchanged.
- `.bench/problems.json` — the benchmark problem set (a retrieved benchmark
  artefact, not the human proof tree); SHA-256
  `74f314445fa5f579d18b03e73c167ea0ca56e0581e26add8a11d8d077f7ea8d4`.
- `research/sealed/targets.json`, `queries.json`, `harness-manifest.json`,
  `frozen.json` — the frozen pilot. All byte-identical to their committed
  digests (`4437f90f…`, `431db5a8…`, `4ceee85b…`, `3ffec918…`).

No `.bench/s2n-bignum/**/proofs/**` file and no `.bench/ml_files/**` file was
opened. The selector hashed the target `.ml` specs; this receipt did not read
them.

## 2. The query-source change and why it is legitimate

XCII.526 found that none of the 35 fresh targets has a pre-retrieved
`.bench/*/<task>/query.txt`, so the extractor recorded 35 `absent` and the
manifest builder refused. The benchmark dataset `.bench/problems.json` carries,
per task, a `query` field containing the formal statement (not the human proof
script). It is the same source XCII.256 used for the frozen 12.

`tools/extract_sealed_queries.py` now has an **opt-in** flag:

- `--query-from-problems`: when no retrieved `query.txt` exists, take the task's
  verbatim `query` field from `.bench/problems.json`, write those exact UTF-8
  bytes, and record
  `source: "problems.json#query"`, `sha256`, `bytes`; the document also records
  the dataset digest as `problems_sha256`.
- Without the flag the tool behaves exactly as before (retrieved `query.txt`
  only; otherwise `absent`). The frozen pilot's `queries.json` is unaffected.

`tools/make_sealed_manifest.py` now validates the source: it accepts a retrieved
`query.txt` path or exactly `problems.json#query`, and refuses anything that is
a `.ml` or otherwise unrecognised. The manifest schema and output are otherwise
unchanged.

The `queries.json` `rule` text for this run says exactly what was used:

> The query is never taken from the proof. A query is recorded from an
> already-retrieved benchmark artefact under .bench/*/<task>/query.txt when one
> exists. With --query-from-problems, and only when no retrieved artefact
> exists, it is taken verbatim from the 'query' field of the benchmark dataset
> .bench/problems.json (a benchmark artefact, not the human proof script) and
> recorded as source 'problems.json#query' with the SHA-256 of the exact bytes
> taken. The upstream .ml proof is only hashed, never opened, parsed, or
> reconstructed from. When neither source exists the status is 'absent'.

**Default behaviour is byte-identical.** Running the un-flagged extractor on the
frozen 12 reproduces the committed `research/sealed/queries.json` exactly:

```
$ python3 tools/extract_sealed_queries.py --out /tmp/frozen-queries.json \
    --queries-dir /mnt/1tb_kingston/Tekmerion/research/sealed/queries
$ cmp /tmp/frozen-queries.json research/sealed/queries.json && echo IDENTICAL
FROZEN_QUERIES_JSON_IDENTICAL
$ git --no-optional-locks status --short research/sealed/queries research/sealed/queries.json
(no output)
```

The builder still accepts the frozen sources (a build over
`research/sealed/{targets,queries}.json` produced 12 tasks without a refusal).
`tests/test_extract_sealed_queries.py` pins both the new source and the unchanged
default; the selector tests and the Rust guards `xcii218`/`xcii230` pass.

## 3. Selection counts (recap from XCII.526)

| quantity | value |
|---|---:|
| live touched ops | 82 |
| exposed pilot tasks excluded | 12 (11 ops) |
| candidate rows | 132 (65 ARM, 67 x86) |
| unique `(op, family)` groups | 35 |
| selected | 35 (18 ARM, 17 x86) |
| distinct selected ops | 7 |
| selection SHA-256 | `46a06997…` |

Ops: `amontsqr` (1), `demont` (8), `edwards25519` (15), `inv` (5),
`montinv` (3), `negmodinv` (1), `sqrt` (2).

## 4. Query extraction — 35 extracted / 0 absent

```
$ tools/cap.sh 8G -- python3 research/sealed/population2/build_artifacts.py extract
extract_sealed_queries: wrote research/sealed/population2/queries.json (extracted=35, absent=0, targets=35)
counts {'absent': 0, 'extracted': 35, 'targets': 35}
problems_sha256 74f314445fa5f579d18b03e73c167ea0ca56e0581e26add8a11d8d077f7ea8d4
sources ['problems.json#query']
statuses ['extracted']
```

`queries.json` SHA-256:
`279a37fdac20924b49dcadceca0622865ad53b109323ef5ceaac76345fc3fe56`.
35 query copies are written under `research/sealed/population2/queries/`; each
is the exact UTF-8 encoding of the dataset `query` field.

| # | task | arch | source | bytes | sha256 |
| ---: | --- | --- | --- | ---: | --- |
| 1 | `arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT` | arm | `problems.json#query` | 792 | `68cf6771b03f9ba080ea0ed5b1acc4034edfc6c9ae95e8d823fb47471303a462` |
| 2 | `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | arm | `problems.json#query` | 667 | `03917cf54006c80d628827777c3d3faea3adad709789579b0466bf454aab668f` |
| 3 | `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | arm | `problems.json#query` | 675 | `d8e651356770a35eee5d0b969d4fbbb0f8963fa25b525170ee48f0a8a70e8fd6` |
| 4 | `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | arm | `problems.json#query` | 703 | `79008415e336e1d43a82948ca868d5425438b98d3d643c2190d64436a8deffcb` |
| 5 | `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | arm | `problems.json#query` | 670 | `818bfdee158f8c40f01a9acf0d496f43c33db7fd24369470c1705102ee1f9aaf` |
| 6 | `arm.bignum_inv_p25519.BIGNUM_INV_P25519_CORRECT` | arm | `problems.json#query` | 1009 | `63d67f62f4ce636593ceea7b75a496815877142e834df51472e8c0efbc116d0b` |
| 7 | `arm.bignum_inv_p384.BIGNUM_INV_P384_CORRECT` | arm | `problems.json#query` | 1014 | `ca82e8c749671e3ce2e2b5407c014d6a705ceff41241ad70dd4f75d31e54233f` |
| 8 | `arm.bignum_inv_sm2.BIGNUM_INV_SM2_CORRECT` | arm | `problems.json#query` | 1013 | `1eb330827f1e6f1e2a82281ce4d9e485f3713a2f38f779a74c92f492d50f878c` |
| 9 | `arm.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT` | arm | `problems.json#query` | 1061 | `5a2d4aebb5d5768afc7db17eb1c4b5f081b9559510edb4e95ae65bf901393ba4` |
| 10 | `arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT` | arm | `problems.json#query` | 1160 | `b1d359312c2691f09612bb47cbc14c90c6921fb20cf5942549deff7bd8c970da` |
| 11 | `arm.edwards25519_decode.EDWARDS25519_DECODE_CORRECT` | arm | `problems.json#query` | 1163 | `4434a66b320b51930faebdf4d22bc07dc6fa77cd1f2349875ac0fb7e6de3c239` |
| 12 | `arm.edwards25519_encode.EDWARDS25519_ENCODE_CORRECT` | arm | `problems.json#query` | 622 | `97177c29ecebba42b9485052c929ac1cfca6ab77cce575f058ffdc5d8dd45c11` |
| 13 | `arm.edwards25519_epadd_alt.EDWARDS25519_EPADD_ALT_CORRECT` | arm | `problems.json#query` | 1323 | `a1c64899703cb68c9c785391435aafd8b3c6864c0d3740df0b6df1e4a3a92371` |
| 14 | `arm.edwards25519_epdouble_alt.EDWARDS25519_EPDOUBLE_ALT_CORRECT` | arm | `problems.json#query` | 1108 | `aa7276c8502e6601f097c4b53e77981182097e6949bad4b1a1d9b0844d295260` |
| 15 | `arm.edwards25519_pdouble_alt.EDWARDS25519_PDOUBLE_ALT_CORRECT` | arm | `problems.json#query` | 1099 | `5d7b6a51c52df2f5d51022c464c6e00f557ad50d765dcb9ecb5ef8afa9b20a33` |
| 16 | `arm.edwards25519_pepadd_alt.EDWARDS25519_PEPADD_ALT_CORRECT` | arm | `problems.json#query` | 1320 | `a2853d0071c2e689d76668760a3b2a9598ef8c8dec0e9f5e77be8c52b8830d6c` |
| 17 | `arm.edwards25519_scalarmulbase_alt.EDWARDS25519_SCALARMULBASE_ALT_CORRECT` | arm | `problems.json#query` | 1265 | `4ff9345c3c05ddaf5d6073bafcc1b7290f09b943c472f04fb18f419ee534bd47` |
| 18 | `arm.edwards25519_scalarmuldouble_alt.EDWARDS25519_SCALARMULDOUBLE_ALT_CORRECT` | arm | `problems.json#query` | 1823 | `4c2cdb233eee3f66a750fd763a2ef95c43f7ba38a2dc03296a38c21573273786` |
| 19 | `x86.bignum_demont.BIGNUM_DEMONT_CORRECT` | x86 | `problems.json#query` | 892 | `245b7c77e1419c6ccd726e25e85d76d747ce1d9677f73f1f03462c3466d94dda` |
| 20 | `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | x86 | `problems.json#query` | 687 | `b974b1244c64bc3b0d60a4f9a965fa3fe31103d9737d0352cad4573cecf27f79` |
| 21 | `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | x86 | `problems.json#query` | 728 | `5f79eed815e5a33414dcd50269054737cdd7d8773b965efe895e41c55d4eafe4` |
| 22 | `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | x86 | `problems.json#query` | 732 | `7b2f4cd0dc1d80c99cec2e2fee3c70cdad82799807c57f7c211fb1bc4ae0a6f8` |
| 23 | `x86.bignum_inv_p256.BIGNUM_INV_P256_CORRECT` | x86 | `problems.json#query` | 927 | `9e0e7814c8797780462a90e1f625e654700fedb5b088e8ad5c8dc2f1cc0206a6` |
| 24 | `x86.bignum_inv_p521.BIGNUM_INV_P521_CORRECT` | x86 | `problems.json#query` | 927 | `10a38a077d67334baeaf2e66c4c578189e7ce43e80827cc84199fe2111b5b08b` |
| 25 | `x86.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT` | x86 | `problems.json#query` | 974 | `3023065eb001ef78aed49b7f3187ab8ebbe9ad6699e4fd95c67c8a199f2625a2` |
| 26 | `x86.bignum_montinv_sm2.BIGNUM_MONTINV_SM2_CORRECT` | x86 | `problems.json#query` | 973 | `d46252a04e43e6a9f032fe1802b326ee837e7ea8f8ff1fc55761cc09cf63cf6e` |
| 27 | `x86.bignum_negmodinv.BIGNUM_NEGMODINV_CORRECT` | x86 | `problems.json#query` | 794 | `f096e86a203f6c822fe4fef306a69a3499094ec3b0085805f7ba18786c84fd31` |
| 28 | `x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT` | x86 | `problems.json#query` | 1128 | `46536215ca4998feba728ddb5e5efb399a10d02f037d76a5f5ab7c3d288eef45` |
| 29 | `x86.edwards25519_decode_alt.EDWARDS25519_DECODE_ALT_CORRECT` | x86 | `problems.json#query` | 1121 | `9698f9cd66d78a63abe617a6202be7b821c73c3d823f332abf7a908ec82dab1a` |
| 30 | `x86.edwards25519_epadd.EDWARDS25519_EPADD_CORRECT` | x86 | `problems.json#query` | 1276 | `9cfdd3cac7b73e7e2c92664dcd56d95e1e7e2e605288d79bbb4bebd3c659d7a8` |
| 31 | `x86.edwards25519_epdouble.EDWARDS25519_EPDOUBLE_CORRECT` | x86 | `problems.json#query` | 1058 | `dd1a010388d50b75a49cb60bb44cdf01cd7cee8f7f072f04a47b8cdaff79a8d8` |
| 32 | `x86.edwards25519_pdouble.EDWARDS25519_PDOUBLE_CORRECT` | x86 | `problems.json#query` | 1049 | `877b4ef0f1615c3d6f93a2c48705b44046e10f11ca45be69167800e70d060a5f` |
| 33 | `x86.edwards25519_pepadd.EDWARDS25519_PEPADD_CORRECT` | x86 | `problems.json#query` | 1270 | `2ef9c7056ddeb39448a75d604888078ad68ef382405c0e20c86472dab20d6d84` |
| 34 | `x86.edwards25519_scalarmulbase.EDWARDS25519_SCALARMULBASE_CORRECT` | x86 | `problems.json#query` | 1167 | `2486808965dcc7e7fa3c33affd9c33ab06a55d6f00f388fb42672841c5945a90` |
| 35 | `x86.edwards25519_scalarmuldouble.EDWARDS25519_SCALARMULDOUBLE_CORRECT` | x86 | `problems.json#query` | 1699 | `f30539d7eb39c5a07e17754f584751333b21c13af036d19b2e68ba38b23b9f50` |

## 5. Harness manifest (reproduced twice)

```
$ tools/cap.sh 8G -- python3 research/sealed/population2/build_artifacts.py manifest
wrote research/sealed/population2/harness-manifest.json (35 tasks)
manifest_sha256 6d345fab10b63ec9092a089fcb64b6db2462663258aa887c8a76ebdc3ad48919
$ sha256sum research/sealed/population2/harness-manifest.json
6d345fab10b63ec9092a089fcb64b6db2462663258aa887c8a76ebdc3ad48919  research/sealed/population2/harness-manifest.json
$ cmp /tmp/hm1.json research/sealed/population2/harness-manifest.json && echo MANIFEST_REPRODUCES
MANIFEST_REPRODUCES
```

**Harness manifest SHA-256:**
`6d345fab10b63ec9092a089fcb64b6db2462663258aa887c8a76ebdc3ad48919`
(`synthetic: false`, 35 `valid` tasks). The builder re-verified every object,
query and human-proof digest from the bytes on disk before writing, and accepted
the `problems.json#query` sources.

## 6. The jail run

```
$ tools/cap.sh --timeout 300 8G -- tools/sealed_jail_selftest.sh
...
SELFTEST_RESULT denied=all object=readable rc=0

$ tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/population2/harness-manifest.json --jail \
    --out research/axis-a/sealed-results-population2.csv --cap 8G --timeout 900
SEALED_SUMMARY synthetic=false tasks=35
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=35
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=35 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=35
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV research/axis-a/sealed-results-population2.csv
cap.sh: group=2821439 rc=0 sampled_group_peak_rss_kb=125088 max_process_vmhwm_kb=25612
harness rc=0
```

Results CSV: `research/axis-a/sealed-results-population2.csv` (35 rows), SHA-256
`f98d7855f0ea7449044806622bd76206f763bfc4c93994da4c391a35e494378e`.
The harness's `detail` column is `cap.sh`'s summary line; the emitter's typed
reason is recovered by the census below.

## 7. Typed refusals (census)

The census re-runs the frozen dispatcher `tools/sealed_compiler.sh` once per
task (directly, not through the jail) to capture the emitted text. Each run is
wrapped by `tools/cap.sh --timeout 900 8G` through
`research/sealed/population2/census_compiler.sh` (the census tool itself exposes
no timeout flag).

```
$ tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_refusal_census.py \
    --manifest research/sealed/population2/harness-manifest.json \
    --out-json research/sealed/population2/sealed-refusals.json \
    --out-md research/sealed/population2/sealed-refusals.md \
    --compiler research/sealed/population2/census_compiler.sh
CENSUS_STAGE stage=emit count=0
CENSUS_STAGE stage=close count=1
CENSUS_STAGE stage=structure count=3
CENSUS_STAGE stage=parse count=0
CENSUS_STAGE stage=registry count=18
CENSUS_STAGE stage=unknown count=13
CENSUS_WROTE json=research/sealed/population2/sealed-refusals.json md=research/sealed/population2/sealed-refusals.md tasks=35
```

Census SHA-256: JSON
`576452bf1c71767da8e4304b2401c2b40ecbf93d9097a10c3c42a8cb1b8a433a`, Markdown
`55d3144c5e037778a46455e14597d41a2bb1116f298dd93fc3a19d58b241df18`.
All 35 exits are `1`; every answer is empty (`answer_bytes=0`); `unknown` is 13,
not 0, and is reported as such (never guessed).

### Complete per-target outcome/refusal table

Reasons are verbatim from the census, with the task id normalised to `<task>` and
the cage-internal object prefix shortened. Raw reasons are in the JSON.

| # | arch | task | harness | exit | census stage | bytes | reason (verbatim, task-normalised) |
| ---: | --- | --- | --- | ---: | --- | ---: | --- |
| 1 | arm | `arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 2 | arm | `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 3 | arm | `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 4 | arm | `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 5 | arm | `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 6 | arm | `arm.bignum_inv_p25519.BIGNUM_INV_P25519_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 7 | arm | `arm.bignum_inv_p384.BIGNUM_INV_P384_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 8 | arm | `arm.bignum_inv_sm2.BIGNUM_INV_SM2_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 9 | arm | `arm.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 10 | arm | `arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 11 | arm | `arm.edwards25519_decode.EDWARDS25519_DECODE_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 12 | arm | `arm.edwards25519_encode.EDWARDS25519_ENCODE_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 13 | arm | `arm.edwards25519_epadd_alt.EDWARDS25519_EPADD_ALT_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 14 | arm | `arm.edwards25519_epdouble_alt.EDWARDS25519_EPDOUBLE_ALT_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 15 | arm | `arm.edwards25519_pdouble_alt.EDWARDS25519_PDOUBLE_ALT_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 16 | arm | `arm.edwards25519_pepadd_alt.EDWARDS25519_PEPADD_ALT_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 17 | arm | `arm.edwards25519_scalarmulbase_alt.EDWARDS25519_SCALARMULBASE_ALT_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 18 | arm | `arm.edwards25519_scalarmuldouble_alt.EDWARDS25519_SCALARMULDOUBLE_ALT_CORRECT` | refused | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "`<task>`" |
| 19 | x86 | `x86.bignum_demont.BIGNUM_DEMONT_CORRECT` | refused | 1 | close | 0 | REFUSED at close: "`<task>`" parses as variable-length modifier (phases=5 direction=up counter=R9 head=0x7e test=0xd1 ret=0x115); no structural close is registered [exit0@0x115 phase=4 source_loads=1 pad=false] - needs full long division of a k-limb value mod an odd n |
| 20 | x86 | `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | refused | 1 | structure | 0 | cannot derive an x86 family from object `.bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o` (op="") |
| 21 | x86 | `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | refused | 1 | structure | 0 | cannot derive an x86 family from object `.bench/s2n-bignum/x86/p384/bignum_demont_p384.o` (op="") |
| 22 | x86 | `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | refused | 1 | structure | 0 | cannot derive an x86 family from object `.bench/s2n-bignum/x86/p384/bignum_demont_p384_alt.o` (op="") |
| 23 | x86 | `x86.bignum_inv_p256.BIGNUM_INV_P256_CORRECT` | refused | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 24 | x86 | `x86.bignum_inv_p521.BIGNUM_INV_P521_CORRECT` | refused | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 25 | x86 | `x86.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT` | refused | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 26 | x86 | `x86.bignum_montinv_sm2.BIGNUM_MONTINV_SM2_CORRECT` | refused | 1 | unknown | 0 | refused: held-out marker "sm2" in task "`<task>`" |
| 27 | x86 | `x86.bignum_negmodinv.BIGNUM_NEGMODINV_CORRECT` | refused | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 28 | x86 | `x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT` | refused | 1 | unknown | 0 | refused: held-out marker "25519" in task "`<task>`" |
| 29 | x86 | `x86.edwards25519_decode_alt.EDWARDS25519_DECODE_ALT_CORRECT` | refused | 1 | unknown | 0 | refused: held-out marker "25519" in task "`<task>`" |
| 30 | x86 | `x86.edwards25519_epadd.EDWARDS25519_EPADD_CORRECT` | refused | 1 | unknown | 0 | refused: held-out marker "25519" in task "`<task>`" |
| 31 | x86 | `x86.edwards25519_epdouble.EDWARDS25519_EPDOUBLE_CORRECT` | refused | 1 | unknown | 0 | refused: held-out marker "25519" in task "`<task>`" |
| 32 | x86 | `x86.edwards25519_pdouble.EDWARDS25519_PDOUBLE_CORRECT` | refused | 1 | unknown | 0 | refused: held-out marker "25519" in task "`<task>`" |
| 33 | x86 | `x86.edwards25519_pepadd.EDWARDS25519_PEPADD_CORRECT` | refused | 1 | unknown | 0 | refused: held-out marker "25519" in task "`<task>`" |
| 34 | x86 | `x86.edwards25519_scalarmulbase.EDWARDS25519_SCALARMULBASE_CORRECT` | refused | 1 | unknown | 0 | refused: held-out marker "25519" in task "`<task>`" |
| 35 | x86 | `x86.edwards25519_scalarmuldouble.EDWARDS25519_SCALARMULDOUBLE_CORRECT` | refused | 1 | unknown | 0 | refused: held-out marker "25519" in task "`<task>`" |

## 8. Outcome and refusal classes

| category | count |
|---|---:|
| `proved` (answer emitted) | 0 |
| engine `refused` (controlled exit 1) | 35 |
| `crashed` (signal / timeout / unrecognised exit) | 0 |
| unexplained crashes | 0 |
| registry | 18 (all ARM) |
| close | 1 (x86 `demont`) |
| structure (`cannot derive an x86 family`) | 3 (x86 `demont` p256_alt/p384/p384_alt) |
| unknown — held-out-marker identifier guard | 9 (8 × `"25519"`, 1 × `"sm2"`) |
| unknown — `unrecognised postcondition equality shape` | 4 (x86 `inv` p256/p521, `montinv` p256, `negmodinv`) |
| emit / parse | 0 / 0 |

Two honesty points the numbers must carry:

1. **The 9 held-out-marker refusals are identifier-level, not structural.** The
   in-repo emitter refuses a task whose *name* carries a held-out marker
   (`"25519"`, `"sm2"`) before it decodes the object (the IX.51 behaviour). This
   is the T11.86.1.4 identifier-dependence issue, not evidence about those
   objects' provability. The census classifies them `unknown` because no typed
   rule matches; the raw reason is retained verbatim.
2. **The 4 `unrecognised postcondition equality shape` refusals are genuine
   emitter refusals** but also fall outside the census's typed rules
   (`unknown`); the raw line is retained, and the stage is not guessed.

## 9. Boundary (explicit)

- `proved` in `tools/sealed_bench.py` means **the construction engine emitted an
  answer**. It is not a checked theorem. Here it is **0**: no answer was emitted
  for any of the 35 targets, so there is nothing to adjudicate.
- A refusal is the engine's controlled `exit 1`, not a counterexample and not a
  correctness claim. A crash and a refusal are different categories; there were
  **0 crashes**.
- This is **not a strict-blind population**. XCII.337 labels the 7 ops as
  *family transfer* (`amontsqr`, `demont`, `negmodinv`, `sqrt`, `edwards25519`)
  or p-curve *accepted-family* transfer (`inv`, `montinv`); the blind core
  (`aes`, `mldsa`, `mlkem`, `sha3`) is excluded by the live-receipt rule. The
  35-target set is the token-level admissible remainder, not a blindness claim.
- The engine is the in-repo `target/release/emit` / `emit_x86` in development
  guard mode. The jail withheld every proof path (`SELFTEST_RESULT denied=all`),
  but this is not a relocated, tree-isolated sealed engine. Even a `proved` row
  here would not establish independent synthesis (same boundary as XCII.481).
- No `.ml` proof was opened. The queries come from the benchmark dataset field
  `problems.json#query`, recorded with the exact byte digest; the proofs were
  only hashed by the selector/builder.
- No kernel verdict is claimed anywhere in this receipt.

## 10. Resource accounting (AGENTS.md §7a)

Before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          73          36           1          17          52
Swap:            125         102          23
$ df -h /mnt/1tb_kingston/Tekmerion
/dev/nvme1n1p1  1.3T  1.2T   72G  95% /mnt/1tb_kingston
```

Available memory 52 GiB ≥ 3 × the 8 GiB cap (24 GiB); free disk 72 GB ≥ 3 GB.
Every engine run was bounded by `tools/cap.sh --timeout 900 8G`, run
sequentially (the harness loops one target at a time; the census likewise). No
proof build was run.

## 11. Validation

```
$ python3 -m unittest tests.test_extract_sealed_queries tests.test_select_sealed_targets
Ran 7 tests ... OK

$ tools/cap.sh --timeout 600 8G -- cargo test --offline \
    --test xcii218_sealed_targets --test xcii230_selector_invariance
test result: ok. 5 passed; 0 failed   (xcii218_sealed_targets)
test result: ok. 3 passed; 0 failed   (xcii230_selector_invariance)
```

`xcii228_sealed_freeze` has **2 pre-existing, unrelated failures** in this
checkout: `the_freeze_is_deterministic` (the rebuilt `target/release/emit`,
6,479,952 bytes, differs from the committed `frozen.json` entry, 6,229,176
bytes) and `the_frozen_artifacts_are_preserved_by_content_id`
(`tools/frozen_artifact.py verify` reports
`emit/emit_x86 MISSING … verify=FAIL problems=2`). I did not modify
`frozen.json`, the artifact store, the emitters, or the freezer; the query-source
change does not touch them. This is the known "a routine rebuild replaces
`target/release/emit`" drift documented in `SELECTION.md` §7.

## 12. Files changed by this task

- `tools/extract_sealed_queries.py` (added `--query-from-problems`; default
  unchanged)
- `tools/make_sealed_manifest.py` (source validation for `problems.json#query`)
- `tests/test_extract_sealed_queries.py` (new)
- `research/sealed/population2/build_artifacts.py` (passes the new flag)
- `research/sealed/population2/README.md` (updated to the resolved state)
- `research/sealed/population2/queries.json` (35 extracted / 0 absent)
- `research/sealed/population2/queries/<task>.txt` (35 query copies)
- `research/sealed/population2/harness-manifest.json` (generated)
- `research/sealed/population2/census_compiler.sh` (timeout wrapper)
- `research/sealed/population2/sealed-refusals.{json,md}` (generated)
- `research/axis-a/sealed-results-population2.csv` (harness output, as named in
  the brief)
- `research/receipts/xcii527-sealed-population2-run.md` (this receipt)

Working tree at the end:

```
$ git --no-optional-locks status --short
 M TODO.md
 M research/sealed/population2/README.md
 M research/sealed/population2/build_artifacts.py
 M research/sealed/population2/queries.json
 M tools/extract_sealed_queries.py
 M tools/make_sealed_manifest.py
?? research/axis-a/sealed-results-population2.csv
?? research/receipts/xcii527-sealed-population2-run.md
?? research/sealed/population2/census_compiler.sh
?? research/sealed/population2/harness-manifest.json
?? research/sealed/population2/queries/
?? research/sealed/population2/sealed-refusals.json
?? research/sealed/population2/sealed-refusals.md
?? tests/test_extract_sealed_queries.py
```

`TODO.md` was already modified before this task and was not touched. The frozen
pilot files are byte-identical. Nothing was committed or pushed.

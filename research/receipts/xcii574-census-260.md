# XCII.574 — emission census 256 → 260 (Montgomery `demont` rows)

- **Date:** 2026-12-13
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `205c95a`.
- **Scope:** finish the `tools/emission_census.py` extension, add the four accepted
  Montgomery benchmark rows to `research/axis-a/current-emission.csv`, refresh the
  emission columns of `research/axis-a/evidence-dimensions.csv`, and run the
  non-regression and dimension checks. This is an **evidence refresh**, not a
  theorem-closing or admission claim.

## 1. Tool changes (`tools/emission_census.py`)

- `resolve_query` now takes the `--sealed-queries` and `--problems` paths from the
  caller instead of reading the module constants, and writes the fallback query
  verbatim from the supplied problem set into `.bench/xcii349/queries/<task>.txt`
  (git-ignored). It never reads a `.ml` proof.
- `load_object_paths(args.artifact_bindings)` is confirmed wired.
- `--spent-manifest` is now repeatable (`action="append"`, default
  `.bench/xcii39/spent-union.json`); a task admitted by a scoped spent allow-list
  is re-answered with `--spent --spent-manifest <that manifest>` rather than a
  hard-coded union path. Both `{"spent": [..]}` and `{"spent": {task: reason}}`
  manifest shapes are accepted.
- Mode selection is measured: the tool tries `--mode answer`, then `--mode
  partial` when the bound observation records an answer, and keeps the emission
  whose bytes equal that answer.

## 2. Guard-mode note (the brief's `--develop` claim is wrong; tree is truth)

The brief stated the emitter admits `arm.bignum_demont_sm2…` with `--develop`.
Measured, it does not. `--develop` is the non-admitting default mode, and `sm2`
is a default held-out marker:

```text
$ target/debug/emit --task arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT --mode partial \
    --out /tmp/sm2.develop.txt \
    --object .bench/s2n-bignum/arm/sm2/bignum_demont_sm2.o \
    --query research/sealed/population2/queries/arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT.txt \
    --develop
refused: held-out marker "sm2" in task "arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT"
rc=1
```

The truthful admission is the scoped spent allow-list already present at
`.bench/xcii558/spent-arm-demont.json` (its note records all ARM `demont` targets
as development-exposed; it is git-ignored scratch). The census tool therefore ran
the four new rows with that manifest added. The emitted bytes are
guard-independent: `partial` for the ARM rows and `answer` for the x86 row were
each reproduced byte-for-byte.

## 3. Non-regression over the 256 committed tasks

Task list built from the committed `current-emission.csv` **before** editing it
(256 tasks). Run under `tools/cap.sh 8G` (host `free -g` gave 87 GB available, above
the 24 GB floor):

```text
$ tools/cap.sh 8G -- python3 tools/emission_census.py \
    --tasks-file /tmp/tasks-256.txt --out /tmp/census-256.csv
wrote /tmp/census-256.csv rows=256
compiler_revision 205c95a0538e5d3bf4b889682d40855f181080cd
emitter_source_sha256 fd0a403f84be11839294abd50eb57f0ae9a443cbba6fbcbf9a9beea5c464a780
cap.sh: group=2584681 rc=0 sampled_group_peak_rss_kb=330708 max_process_vmhwm_kb=186636
```

Row-by-row comparison against the committed file:

```text
old rows 256 new rows 256
EMITTED CHANGED 0 []
MATCHES CHANGED 0 []
```

**Result: emitted `0` changed, `matches` `0` changed.** The committed census was
then safe to update.

## 4. The four new rows (merged and sorted into the census)

```text
$ tools/cap.sh 8G -- python3 tools/emission_census.py \
    --task arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT \
    --task arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT \
    --task arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT \
    --task x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=260
compiler_revision 205c95a0538e5d3bf4b889682d40855f181080cd
emitter_source_sha256 fd0a403f84be11839294abd50eb57f0ae9a443cbba6fbcbf9a9beea5c464a780
  arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT emitted=f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638 audit=f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638 matches=yes emitter=b588d1e9aa07f5157a4dad4c8a2af2e0fb25e105a2b5a41fcc1f025f75dd10ae
  arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT emitted=43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7 audit=43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7 matches=yes emitter=b588d1e9aa07f5157a4dad4c8a2af2e0fb25e105a2b5a41fcc1f025f75dd10ae
  arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT emitted=eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7 audit=eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7 matches=yes emitter=b588d1e9aa07f5157a4dad4c8a2af2e0fb25e105a2b5a41fcc1f025f75dd10ae
  x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT emitted=bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7 audit=bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7 matches=yes emitter=10695f23f16080300b30f19640b9caa2c47dfe7faadc2dde35ff0ae8e1989dfb
cap.sh: group=2587395 rc=0 sampled_group_peak_rss_kb=206284 max_process_vmhwm_kb=184936
```

| task | mode | emitted sha256 | bytes | matches |
|---|---|---|---|---|
| `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | `partial` | `f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638` | 1681 | yes |
| `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | `partial` | `43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7` | 1680 | yes |
| `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | `partial` | `eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7` | 6614 | yes |
| `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | `answer` | `bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7` | 2054 | yes |

Byte sizes are the measured out-file sizes; they equal the bound certificates'
`certificate.bytes` in each task's `observation.json`. The census is now 260 rows.

The four new rows carry the current debug emitter digest
(`arm b588d1e9…`, `x86 10695f23…`) because the emitter was rebuilt; the 256
pre-existing rows keep their previously recorded digests because the tool
rewrites only the named rows. The check that matters is `emitted_sha256` and
`matches`, both held at `0` changed in §3, and `--check-emission` judges on the
source identity, not the binary digest.

## 5. Evidence-dimensions refresh and checks

```text
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py \
    --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 260
  changed 4
  emitter_source_sha256 fd0a403f84be11839294abd50eb57f0ae9a443cbba6fbcbf9a9beea5c464a780
```

Exactly the four new rows changed (their emission columns moved from
`unavailable-components:…certificate-no-recorded-emission-row` to `yes`).

```text
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py \
    --check-dimensions research/axis-a/evidence-dimensions.csv
rows 260
dimensions_checked 2340
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

```text
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py \
    --check-emission research/axis-a/current-emission.csv
...
emitter_source_sha256 fd0a403f84be11839294abd50eb57f0ae9a443cbba6fbcbf9a9beea5c464a780
emitter_binary_sha256 arm=b588d1e9aa07f5157a4dad4c8a2af2e0fb25e105a2b5a41fcc1f025f75dd10ae
emitter_binary_sha256 x86=10695f23f16080300b30f19640b9caa2c47dfe7faadc2dde35ff0ae8e1989dfb
rows 260
currently_reproducible_yes 214
currently_reproducible_not_yes 46
(exit 1 — expected: the 46 known non-reproducible rows)
```

## 6. Composition of the 46 non-reproducible rows

`--check-emission` reports **214 yes / 46 not-yes**. The 46 are **44
`transplanted:` coverage rows + 2 non-transplanted rows**, and the two are the
`bignum_madd` pair:

- `arm.bignum_madd.BIGNUM_MADD_CORRECT`
- `x86.bignum_madd.BIGNUM_MADD_CORRECT`

Both carry a recorded supersession: `research/receipts/xcii81-superseded-madd.md`
marks them `superseded` in `coverage.csv`; `research/receipts/xcii479-census-rebind.md`
§A.4 records the same 46-row split and the two `bignum_madd` digests. The 44
transplanted rows are historical coverage rows whose accepted identity the current
tree cannot re-emit (full digest pairs are in `current-emission.csv`). So the real
unexplained gap is **2 rows, not 46**, and those 2 are already receipted as
superseded.

## 7. Tree state

Files changed by this work:

- `tools/emission_census.py` (extension; pre-existing orchestrator edit plus the
  wiring fixes above)
- `research/axis-a/current-emission.csv` (+4 rows, CRLF preserved, 4/0 numstat)
- `research/axis-a/evidence-dimensions.csv` (4 rows changed, 4/4 numstat)
- `research/receipts/xcii574-census-260.md` (this receipt)

`research/axis-a/evidence-keys.csv` was not touched. No `.ml` proof, sealed
population, `coverage.csv`, or `s2n-bignum` source was modified.

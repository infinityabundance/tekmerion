# XCII.585 — refresh the emission census and fold only the emission columns

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `a0a2123` (not switched; no commit, no push, no tag)
- **Deliverable:** the committed census was stale relative to the current emitter
  source after the certified-recurrence work, so the canonical fold reported
  `currently_reproducible yes=0 … unknown=215`. Re-run the full census at the
  current tree, show the emitted-answer rows did not regress, fold only
  `currently_reproducible` / `currently_reproducible_reason`, and re-check.
- **Result in one line:** census is now **261 rows** at source identity
  `e619060e…8f1b5`; the fold is **yes=215 / no=46 / unknown=0** and
  `policy_regressions 0`. No pre-existing `emitted_sha256` or `matches` changed.
- **Scope:** emission-only. No HOL, no `cargo`, no `src/` change, no
  `coverage.csv` / `TODO.md` / `README.md` / `research/sealed/**` edit.

## 0. Resource record

`free -g` before the census:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          29          81           0          15          95
Swap:            125          54          71
```

Disk: 42 GB free on `/mnt/1tb_kingston` (97% used) before the run. The census ran
under `tools/cap.sh --timeout 1800 8G`; no cap fired
(`sampled_group_peak_rss_kb=334700`, `max_process_vmhwm_kb=187084`). Wall time
1 m 23 s.

The emitter binaries were already built from the current source at run time:
no `src/**/*.rs`, `Cargo.toml` or `Cargo.lock` is newer than `target/debug/emit`.
The source identity below is therefore the identity of the code that produced
the bytes, and the binary digests are the ones actually executed:

| arch | emitter | sha256 |
|---|---|---|
| arm | `target/debug/emit` | `3d51427b438b6923aa7f11bfbdd30000ab88a33bf943b1a50b66b187b9a843fe` |
| x86 | `target/debug/emit_x86` | `7c85a5d23218820d0ec9aa26331a750a057ab4d2d85058ea93f418fbc3503663` |

`emitter_source_sha256 = e619060ed84c4b077762aaa12a3d7439c44dfa06da1ab1fada4dcffb5988f1b5`
(previously recorded in every census row as `fd0a403f…464a780`).

## 1. Task list

`research/axis-a/current-emission.csv` held **260** data rows and
`research/axis-a/evidence-dimensions.csv` held **261**: the missing row is the
newly admitted `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT`, which is
already present in the identity audit (261 tasks). The list was therefore the 260
existing rows plus that task, **261** in total.

```console
$ python3 - <<'EOF'
import csv
tasks=[r['task'] for r in csv.DictReader(open('research/axis-a/current-emission.csv'))]
new='arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT'
if new not in tasks: tasks.append(new)
open('/tmp/xcii585-tasks.txt','w').write('\n'.join(tasks)+'\n')
print(len(tasks), tasks[-1])
EOF
261 arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT
```

The scoped ARM-demont spent manifest must be passed as well. The tool's default
is `.bench/xcii39/spent-union.json`, which does **not** admit `sm2`, `p521` or
`p256k1`; without the scoped manifest the emitter refuses with
`held-out marker "sm2"`. `.bench/xcii558/spent-arm-demont.json` is the manifest
the two pre-existing scoped rows already used.

## 2. Census run

```console
$ tools/cap.sh --timeout 1800 8G -- python3 tools/emission_census.py \
    --tasks-file /tmp/xcii585-tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=261
compiler_revision a0a2123fd767a20bba870253f83d793d9cc9bcfd
emitter_source_sha256 e619060ed84c4b077762aaa12a3d7439c44dfa06da1ab1fada4dcffb5988f1b5
  ... (261 per-task lines) ...
cap.sh: group=3719549 rc=0 sampled_group_peak_rss_kb=334700 max_process_vmhwm_kb=187084
```

The new row, measured from bytes:

| column | value |
|---|---|
| task | `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` |
| emission_path | `standard` |
| emitted_sha256 | `9f9847e879f218e77ce03e8e6413a3953a3efd8bc2683e4007491bfd0fbc0f68` |
| audit_sha256 | `9f9847e879f218e77ce03e8e6413a3953a3efd8bc2683e4007491bfd0fbc0f68` |
| matches | `yes` |
| command | `target/debug/emit --task … --mode answer --out … --object .bench/s2n-bignum/arm/secp256k1/bignum_demont_p256k1.o --query research/sealed/population2/queries/… --spent --spent-manifest .bench/xcii558/spent-arm-demont.json` |
| compiler_revision | `a0a2123fd767a20bba870253f83d793d9cc9bcfd` |
| emitter_sha256 / emitter_bytes_sha256 | `3d51427b…a843fe` |
| emitter_source_sha256 | `e619060e…8f1b5` |

`matches` distribution over the 261 rows: **yes=215, no=46**.

## 3. Non-regression compare against `HEAD`

```console
$ git show HEAD:research/axis-a/current-emission.csv > /tmp/xcii585-old-emission.csv
$ python3 - <<'EOF'
import csv
old={r['task']:r for r in csv.DictReader(open('/tmp/xcii585-old-emission.csv'))}
new={r['task']:r for r in csv.DictReader(open('research/axis-a/current-emission.csv'))}
print("old rows",len(old),"new rows",len(new))
print("added",sorted(set(new)-set(old)))
print("removed",sorted(set(old)-set(new)))
ed=[t for t in old if old[t]['emitted_sha256']!=new[t]['emitted_sha256']]
md=[t for t in old if old[t]['matches']!=new[t]['matches']]
print("emitted changed",len(ed))
print("matches changed",len(md))
EOF
old rows 260 new rows 261
added ['arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT']
removed []
emitted changed 0
matches changed 0
```

- `emitted_sha256` changed: **0** tasks.
- `matches` changed: **0** tasks.
- `audit_sha256` changed: **0** tasks.
- `emission_path` changed: **0** tasks.
- The only added row is `arm.bignum_demont_p256k1`.
- Metadata refreshed on every pre-existing row as expected: `compiler_revision`
  260, `emitter_sha256` 260, `emitter_bytes_sha256` 260,
  `emitter_source_sha256` 260 (the stale `fd0a403f…` → `e619060e…`).
- `command` changed on 256 rows, solely because the shipped tool now resolves
  `--object <artifact-bindings>` and `--query <sealed-or-cached query>` that the
  older generator left implicit; the four rows that already carried the full
  command (`arm.bignum_demont_{p256,p521,sm2}`, `x86.bignum_demont_p256_alt`)
  are byte-identical. No answer changed.

No non-Montgomery (or any) row changed its emitted digest or match verdict, so
no restore was needed.

## 4. Fold (emission columns only)

```console
$ python3 tools/evidence_dimensions.py \
    --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 261
  changed 215
  emitter_source_sha256 e619060ed84c4b077762aaa12a3d7439c44dfa06da1ab1fada4dcffb5988f1b5
```

The 215 changed rows are exactly the 215 rows that were `unknown` for the stale
source reason `stale-emitter-source:recorded=fd0a403f…:current=e619060e…`. A
column diff against `HEAD` confirms only two columns moved:

```text
columns changed in evidence-dimensions: ['currently_reproducible', 'currently_reproducible_reason']
tasks changed: 215
```

### Emission check

```console
$ python3 tools/evidence_dimensions.py \
    --check-emission research/axis-a/current-emission.csv
  ... (one line per non-reproducible row) ...
emitter_source_sha256 e619060ed84c4b077762aaa12a3d7439c44dfa06da1ab1fada4dcffb5988f1b5
emitter_binary_sha256 arm=3d51427b438b6923aa7f11bfbdd30000ab88a33bf943b1a50b66b187b9a843fe
emitter_binary_sha256 x86=7c85a5d23218820d0ec9aa26331a750a057ab4d2d85058ea93f418fbc3503663
rows 261
currently_reproducible_yes 215
currently_reproducible_not_yes 46
(exit 1 — expected: the 46 known non-reproducible rows)
```

### Dimensions check

```console
$ python3 tools/evidence_dimensions.py \
    --check-dimensions research/axis-a/evidence-dimensions.csv
rows 261
dimensions_checked 2349
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
(exit 0)
```

`policy_regressions` is **0**.

## 5. Reproducible split and the 46 composition

`currently_reproducible` is **yes=215 / no=46 / unknown=0**.

The non-reproducible set is **identical** to HEAD's 46-row set (no task added or
removed). Its composition still holds: **44 `transplanted:` coverage rows + 2
generated `madd` supersessions**. Classified from `research/axis-a/coverage.csv`
(read-only):

```text
transplanted (44)
  xcii17-montgomery.md            6
  xcii18-montgomery-nonalt.md     2
  xcii19-x86-montgomery.md        6
  xcii20-x86-amontmul.md          8
  xcii13-karatsuba-product.md     1
  xcii14-karatsuba-3limb.md       1
  xcii16-compositional-modp.md    4
  xcii36-fixed-width-select.md    6
  xcii35-word-functional.md       2
  xcii53-modular-loops.md         8
generated (2) — the bignum_madd pair
  arm.bignum_madd.BIGNUM_MADD_CORRECT  generated:research/receipts/xcii245-zero-trip.md
  x86.bignum_madd.BIGNUM_MADD_CORRECT  generated:research/receipts/xcii403-madd-closure.md
```

Both `madd` rows are receipted supersessions (`xcii81-superseded-madd.md`,
`xcii479-census-rebind.md` §A.4); their `matches` remains `no` and is unchanged
from HEAD. The new `demont_p256k1` row is **yes**, so the non-reproducible set
did not grow.

## 6. Tree state

Files changed by this task:

```text
$ git status --short
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M research/receipts/xcii585-census-refresh.md
```

- `research/axis-a/current-emission.csv` — 261 rows, CRLF preserved, all
  pre-existing answers byte-identical; one added row; metadata re-measured.
- `research/axis-a/evidence-dimensions.csv` — 215 rows, only
  `currently_reproducible` + `currently_reproducible_reason` rewritten.
- `research/receipts/xcii585-census-refresh.md` — this receipt.

`research/axis-a/evidence-keys.csv`, the completeness files, `coverage.csv`,
`TODO.md`, `README.md` and `research/sealed/**` were **not** touched by the fold,
so no restore was required.

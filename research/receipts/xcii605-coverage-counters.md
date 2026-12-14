# XCII.605 — separate the ledger-accepted counter from the documented official-evaluator `OK` counter

Date: 2026-12-14
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging`; HEAD at the run: `2461d0b`.

**Result in one line:** the reviewer's coverage-terminology point is made explicit
and the two counters are named and measured separately: **272/898** ledger accepted
rows (`status = official_accepted`) and **271/272** accepted rows resting on a
documented unmodified official-evaluator `OK` receipt; the remaining one
(`x86.bignum_madd`, the 256th row) is admitted by the sealed kernel-checked
`CheckedVerdict` from the emitter-only answer (XCII.403/XCII.438/XCII.440), not a
new official-evaluator run. No ledger JSON or CSV was changed.

## 1. The reviewer's point (T11.103.6)

> "Coverage terminology: the ledger counts 256 accepted results, but only 255 have
> the documented official-evaluator acceptance. Those should remain separate
> counters."

The numbers have since moved from 256 to 272 accepted ledger rows, but the
distinction the reviewer identifies is still real: `status = official_accepted`
in `research/axis-a/coverage.csv` is the ledger's admission status (retrospective
functional-correctness acceptance in development mode), and it is not identical
to the set of accepted rows with a documented unmodified official-evaluator `OK`
run.

## 2. What the ledger and receipts actually say

- `research/axis-a/coverage-summary.json` (read-only, observed): `total` = 898,
  `official_accepted` = 272, `official_failure` = 0, `superseded` = 0,
  `unsupported` = 626, `by_arch.arm.accepted` = 128, `by_arch.x86.accepted` = 144,
  `provenance` = 123 structural / 78 ported / 71 mixed, `construction` = 228
  generated / 44 transplanted.
- `research/axis-a/coverage.csv` (read-only, observed): 898 data rows, 272 with
  `status = official_accepted`, 626 `unsupported`, 0 `superseded`.
- The union of `OK` rows across all `research/receipts/xcii*official-eval*.csv`
  files has 272 distinct tasks. One of those lines is historical:
  `x86.bignum_madd.BIGNUM_MADD_CORRECT,OK` in
  `research/receipts/xcii58-official-eval-madd-shifts.csv`. It belongs to the
  answer superseded in XCII.81; the current accepted row's `construction` is
  `generated:research/receipts/xcii403-madd-closure.md`, and XCII.438/XCII.440
  record a sealed `CheckedVerdict`, not an official-evaluator run.
- The post-256 accepted rows each have an unmodified official-evaluator `OK`
  receipt:
  - XCII.564 — 2 rows (`arm.bignum_demont_p256`, `arm.bignum_demont_sm2`);
  - XCII.569 — 1 row (`arm.bignum_demont_p521`);
  - XCII.571 — 1 row (`x86.bignum_demont_p256_alt`);
  - XCII.584 — 1 row (`arm.bignum_demont_p256k1`); XCII.583 is the certified
    recurrence / benchmark-folds receipt and supplies construction provenance for
    this row, but its official-evaluator `OK` run is recorded in XCII.584.
  - XCII.592 — 4 rows (`x86.bignum_demont_sm2`, `x86.bignum_mod_sm2_4`,
    `arm.bignum_optneg_sm2`, `x86.bignum_optneg_p25519`);
  - XCII.593 — 1 row (`x86.bignum_optneg_sm2`);
  - XCII.594 — 6 rows (`arm.bignum_mod_m25519_4`, `arm.bignum_mod_n256k1_4`,
    `arm.bignum_mod_nsm2_4`, `x86.bignum_mod_m25519_4`,
    `x86.bignum_mod_n256k1_4`, `x86.bignum_mod_nsm2_4`).
  Total post-256 official-eval `OK` rows = 16.

## 3. The two counters and their measurement rules

| counter | value | measurement rule |
| --- | ---: | --- |
| 1 — ledger accepted rows | **272 / 898** | `research/axis-a/coverage.csv` rows with `status = official_accepted` (retrospective functional-correctness acceptance, development mode, unlimited checker iterations). Equals `coverage-summary.json` `official_accepted`. |
| 2 — documented official-evaluator `OK` runs | **271 / 272** | Accepted rows whose admission rests on an unmodified official-evaluator `OK` receipt: the 255 rows accepted before the 256th, plus the 16 post-256 rows admitted through official-eval `OK` + dependency-closed replay. The one accepted row outside this counter is the 256th, `x86.bignum_madd`, admitted by a sealed `CheckedVerdict` (XCII.403; emitter-only answer XCII.438, re-run XCII.440). |

The counters are separate and named in the prose wherever coverage is printed.

## 4. Files changed

- `README.md` — named counter 1 (`272/898`, ledger `status = official_accepted`)
  and counter 2 (`271/272`, documented official-evaluator `OK` runs) in the
  coverage-ledger summary, the Results table and its Scope column, the counters
  paragraph after the table, the coverage figures in the synthesis section, the
  "Coverage is not one number" paragraph, and the "What is not claimed" paragraph
  (whose stale `259` count was updated to the ledger-derived `272`, with both
  counters named).
- `research/axis-a/REPORT.md` — it conflated the two counters (source of verdicts
  described as the union of official-evaluator CSVs; `official_accepted` defined
  as official-evaluator acceptance) and carried stale pre-XCII.246 totals. Rewrote
  the header, files-table note, state section and status vocabulary with the
  two counters, their rules, the current derived totals from `coverage.csv`, and
  the XCII.58 historical-`OK` caveat.
- `research/receipts/xcii605-coverage-counters.md` — this receipt.

No file under `research/axis-a/*.json` or `*.csv` was modified.

## 5. Command output (verbatim)

Derivation of the counter-2 number from the ledger and verdict CSVs:

```text
$ python3 - <<'PY'
import csv, glob, os

with open('research/axis-a/coverage.csv', newline='') as f:
    rows = list(csv.DictReader(f))
accepted = {r['task']: r for r in rows if r['status'] == 'official_accepted'}
print("coverage.csv rows=%d official_accepted=%d" % (len(rows), len(accepted)))

def ok_tasks(patterns):
    out = {}
    for pat in patterns:
        for path in sorted(glob.glob(pat)):
            with open(path, newline='') as f:
                for row in csv.reader(f):
                    if len(row) == 2 and row[1].strip() == 'OK':
                        out.setdefault(row[0].strip(), []).append(os.path.basename(path))
    return out

post_patterns = [
    'research/receipts/xcii564-official-eval-*.csv',
    'research/receipts/xcii569-official-eval-*.csv',
    'research/receipts/xcii571-official-eval-*.csv',
    'research/receipts/xcii584-official-eval-*.csv',
    'research/receipts/xcii592-official-eval-*.csv',
    'research/receipts/xcii593-official-eval-*.csv',
    'research/receipts/xcii594-official-eval-*.csv',
]
post = ok_tasks(post_patterns)
all_ok = ok_tasks(['research/receipts/xcii*official-eval*.csv'])
x86madd = 'x86.bignum_madd.BIGNUM_MADD_CORRECT'
prior = set(all_ok) - set(post) - {x86madd}
print("post-256 official-eval OK tasks=%d (all accepted=%s)" % (len(post), set(post) <= set(accepted)))
for t in sorted(post):
    print("  POST", t, "->", ",".join(post[t]))
print("prior official-eval OK tasks (excl. post-256 and x86.bignum_madd)=%d (all accepted=%s)" % (len(prior), prior <= set(accepted)))
print("documented official-evaluator OK counter = %d + %d = %d" % (len(prior), len(post), len(prior) + len(post)))
print("accepted rows not in official-evaluator OK counter =", sorted(set(accepted) - prior - set(post)))
print("x86.bignum_madd construction =", accepted[x86madd]['construction'])
print("x86.bignum_madd historical OK CSVs =", all_ok.get(x86madd))
PY
coverage.csv rows=898 official_accepted=272
post-256 official-eval OK tasks=16 (all accepted=True)
  POST arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT -> xcii564-official-eval-demont.csv
  POST arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT -> xcii584-official-eval-demont-p256k1.csv
  POST arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT -> xcii569-official-eval-demont-p521.csv
  POST arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT -> xcii564-official-eval-demont.csv
  POST arm.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT -> xcii594-official-eval-arm-m25519-4.csv
  POST arm.bignum_mod_n256k1_4.BIGNUM_MOD_N256K1_4_CORRECT -> xcii594-official-eval-arm-n256k1-4.csv
  POST arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT -> xcii594-official-eval-arm-nsm2-4.csv
  POST arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT -> xcii592-official-eval-optneg-sm2.csv
  POST x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT -> xcii571-official-eval-x86-demont.csv
  POST x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT -> xcii592-official-eval-demont-sm2.csv
  POST x86.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT -> xcii594-official-eval-x86-m25519-4.csv
  POST x86.bignum_mod_n256k1_4.BIGNUM_MOD_N256K1_4_CORRECT -> xcii594-official-eval-x86-n256k1-4.csv
  POST x86.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT -> xcii594-official-eval-x86-nsm2-4.csv
  POST x86.bignum_mod_sm2_4.BIGNUM_MOD_SM2_4_CORRECT -> xcii592-official-eval-mod-sm2-4.csv
  POST x86.bignum_optneg_p25519.BIGNUM_OPTNEG_P25519_CORRECT -> xcii592-official-eval-optneg-p25519.csv
  POST x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT -> xcii593-official-eval-optneg-sm2.csv
prior official-eval OK tasks (excl. post-256 and x86.bignum_madd)=255 (all accepted=True)
documented official-evaluator OK counter = 255 + 16 = 271
accepted rows not in official-evaluator OK counter = ['x86.bignum_madd.BIGNUM_MADD_CORRECT']
x86.bignum_madd construction = generated:research/receipts/xcii403-madd-closure.md
x86.bignum_madd historical OK CSVs = ['xcii58-official-eval-madd-shifts.csv']
```

Ledger status and summary check:

```text
$ python3 - <<'PY'
import csv
from collections import Counter
with open('research/axis-a/coverage.csv', newline='') as f:
    rows = list(csv.DictReader(f))
acc = [r for r in rows if r['status']=='official_accepted']
print("total rows", len(rows), "accepted", len(acc))
print("status", Counter(r['status'] for r in rows))
print("by arch", Counter(r['arch'] for r in acc), "unsupported", Counter(r['arch'] for r in rows if r['status']=='unsupported'))
print("provenance", Counter(r['provenance'] for r in acc))
print("solver", Counter(r['solver'] for r in acc))
print("construction kind", Counter(r['construction'].split(':')[0] for r in acc))
print("unrecorded", sum(1 for r in acc if r['construction']=='unrecorded'))
ops = Counter(r['op'] for r in acc)
print("accepted by op:", ", ".join(f"`{k}` {v}" for k,v in sorted(ops.items())))
print("superseded", [r['task'] for r in rows if r['status']=='superseded'])
PY
total rows 898 accepted 272
status Counter({'unsupported': 626, 'official_accepted': 272})
by arch Counter({'x86': 144, 'arm': 128}) unsupported Counter({'arm': 335, 'x86': 291})
provenance Counter({'structural': 123, 'ported': 78, 'mixed': 71})
solver Counter({'solver-free': 203, 'solver-assisted': 69})
construction kind Counter({'generated': 228, 'transplanted': 44})
unrecorded 0
accepted by op: `add` 15, `bigendian` 12, `bitsize` 2, `cld` 2, `clz` 2, `copy` 2, `ctd` 2, `ctz` 2, `demont` 6, `digit` 2, `digitsize` 2, `double` 12, `eq` 2, `even` 2, `fromlebytes` 2, `ge` 3, `gt` 3, `half` 10, `iszero` 2, `le` 3, `littleendian` 12, `lt` 3, `madd` 2, `mod` 15, `modadd` 2, `moddouble` 2, `modoptneg` 2, `modsub` 2, `montmul` 13, `montsqr` 9, `mul` 13, `muladd10` 1, `mux` 6, `neg` 12, `nonzero` 6, `odd` 2, `of` 2, `optadd` 2, `optneg` 11, `optsub` 2, `pow2` 2, `shl` 2, `shr` 2, `sqr` 13, `sub` 15, `tolebytes` 2, `triple` 15, `word` 14
superseded []
```

## 6. What was not verified

The 255 prior rows' individual official-evaluator `OK` receipts were not re-run
or individually re-inspected here; the count is derived from the union of the
frozen `research/receipts/xcii*official-eval*.csv` `OK` lines (excluding the
post-256 receipts and the historical XCII.58 `x86.bignum_madd` line). No proof
or evaluator run was performed for this documentation task.

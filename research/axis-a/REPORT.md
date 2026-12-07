# Axis A — 898-task coverage ledger

- **Corpus:** s2n-bignum-bench v1.1, `functional_correctness` only. **898 tasks** (ARM 463, x86 435).
- **Source of verdicts:** the union of the frozen official-evaluator receipt CSVs under `research/receipts/`
  (`xcii1-official-eval-48.csv` through `xcii245-official-eval-madd.csv`; see the `source`
  field of `coverage-summary.json` for the list).
- **Generated:** from `.bench/s2n-bignum-bench/problems.json` + the verdict CSVs. Totals are derived
  from the ledger, never hand-typed. This file is regenerated from `coverage.csv` by
  `.bench/xcii100/gen_aggregates100.py`.

## Files

| file | contents |
|---|---|
| `coverage.csv` | 898 rows: `task,arch,op,family,status,solver,provenance,construction`. `status` ∈ {`official_accepted`, `superseded`, `unsupported`}. `superseded` marks an answer the official evaluator once accepted but the current tree can no longer emit; it is not counted as accepted. `construction` is empty for non-accepted rows and otherwise `generated:<receipt>`, `transplanted:<receipt>` or `unrecorded`. |
| `coverage-summary.json` | machine-readable totals (total, per-arch accepted/unsupported). |
| `coverage-by-family.csv` | `family,total,accepted,superseded,unsupported` (family is the curve token, or empty for a generic routine with no curve suffix). |
| `coverage-by-op.csv` | `op,total,accepted,superseded,unsupported` where `op` is the first routine token after `bignum_`. Sums to 898/254 accepted + 1 superseded. |

## State (derived)

- Total **898**; ARM 463, x86 435.
- Official accepted **254** (ARM 120, x86 134); **superseded 1** (`x86` `bignum_madd`, XCII.81: the current tree refuses the x86 madd close; the ARM `bignum_madd` was re-emitted and re-evaluated in XCII.245/XCII.246); unsupported **643**. Accepted + superseded + unsupported = 898.
- Construction (T6.1.1): **210 generated / 44 transplanted / 0 unrecorded**. The construction column records
  origin (compiler-built vs disclosed port), not textual similarity. Provenance (measured token class):
  **115 structural / 72 ported / 67 mixed**; the autonomous text-structural headline is **114**, excluding the
  one structural-provenance row whose construction is a transplant (`arm.bignum_mul_4_8`).
- Accepted by operation: `add` 15, `bigendian` 12, `bitsize` 2, `cld` 2, `clz` 2, `copy` 2, `ctd` 2, `ctz` 2, `digit` 2, `digitsize` 2, `double` 12, `eq` 2, `even` 2, `fromlebytes` 2, `ge` 3, `gt` 3, `half` 10, `iszero` 2, `le` 3, `littleendian` 12, `lt` 3, `madd` 1, `mod` 8, `modadd` 2, `moddouble` 2, `modoptneg` 2, `modsub` 2, `montmul` 13, `montsqr` 9, `mul` 13, `mux` 6, `neg` 12, `nonzero` 6, `odd` 2, `of` 2, `optadd` 2, `optneg` 8, `optsub` 2, `pow2` 2, `shl` 2, `shr` 2, `sqr` 13, `sub` 15, `tolebytes` 2, `triple` 15, `word` 14.
- Coverage: 254/898 = **28.29%**. Consistent with `coverage-summary.json` and the verdict CSVs: the ledger's
  accepted ∪ superseded set equals the union of the CSVs' `OK` sets (checked by `tests/axis_a_ledger.rs`).
- **Solver split:** 185 of 254 are solver-free; 69 are solver-assisted.

## Status vocabulary

Three statuses appear today: `official_accepted` (the current tree emits the answer and the official
evaluator accepted it), `superseded` (the official evaluator accepted it, but the current tree can no longer
emit it), and `unsupported`. A `superseded` row is never counted as accepted; it records a real historical
`OK` that no longer describes the shipped compiler.

## Regeneration

Every aggregate is recomputed from `coverage.csv` by `.bench/xcii100/gen_aggregates100.py`; no aggregate is
hand-edited. The historical `coverage.csv` derivation from `problems.json` and the verdict CSVs is recorded
in the XCII.1 receipt.

# Axis A — 898-task coverage ledger

- **Corpus:** s2n-bignum-bench v1.1, `functional_correctness` only. **898 tasks** (ARM 463, x86 435).
- **Two counters, kept separate.**
  - **Counter 1 — ledger accepted rows:** **279 / 898**, measured by `status = official_accepted`
    in `research/axis-a/coverage.csv` (retrospective functional-correctness acceptance in
    development mode, unlimited checker iterations). Totals are derived from the ledger, never
    hand-typed.
  - **Counter 2 — documented official-evaluator `OK` runs:** **278 / 279** accepted rows rest on an
    unmodified official-evaluator `OK` receipt: the 255 rows accepted before the 256th, plus the
    23 post-256 rows admitted through official-eval `OK` + dependency-closed replay (XCII.564 2,
    XCII.569 1, XCII.571 1, XCII.584 1, XCII.592 4, XCII.593 1, XCII.594 6, XCII.636 1,
    XCII.649 1, XCII.668 2, XCII.682 3). The remaining
    **1 / 279**, the 256th row `x86.bignum_madd`, is admitted by a sealed kernel-checked
    `CheckedVerdict` from the emitter-only answer (XCII.403/XCII.438/XCII.440), not a new
    official-evaluator run. Its historical `OK` line in `xcii58-official-eval-madd-shifts.csv`
    belongs to the answer superseded in XCII.81, not to the current sealed close.
- **Generated:** from `.bench/s2n-bignum-bench/problems.json` + the verdict CSVs. Totals are derived
  from the ledger, never hand-typed. This file is regenerated from `coverage.csv` by the
  deterministic XCII.763 refresh script (see `research/receipts/xcii763-release-0.5.7-prep.md`).

## Files

| file | contents |
|---|---|
| `coverage.csv` | 898 rows: `task,arch,op,family,status,solver,provenance,construction`. `status` ∈ {`official_accepted`, `superseded`, `unsupported`}. `official_accepted` is counter 1 (ledger admission); it is not the same as the official-evaluator `OK` counter, because `x86.bignum_madd` is admitted by a sealed `CheckedVerdict`. `superseded` marks an answer the official evaluator once accepted but the current tree can no longer emit; it is not counted as accepted. `construction` is empty for non-accepted rows and otherwise `generated:<receipt>`, `transplanted:<receipt>` or `unrecorded`. |
| `coverage-summary.json` | machine-readable totals (total, per-arch accepted/unsupported). |
| `coverage-by-family.csv` | `family,total,accepted,superseded,unsupported` (family is the curve token, or empty for a generic routine with no curve suffix). |
| `coverage-by-op.csv` | `op,total,accepted,superseded,unsupported` where `op` is the first routine token after `bignum_`. Sums to 898/279 accepted + 0 superseded. |

## State (derived)

- Total **898**; ARM 463, x86 435.
- **Counter 1 — ledger accepted rows: 279** (ARM 128, x86 151), measured by
  `status = official_accepted` in `coverage.csv` (retrospective functional-correctness acceptance,
  development mode); **superseded 0**; unsupported **619**. 279 + 0 + 619 = 898.
- **Counter 2 — documented official-evaluator `OK` runs: 278 / 279** accepted rows rest on an
  unmodified official-evaluator `OK` receipt: 255 rows accepted before the 256th plus the 23
  post-256 rows admitted through official-eval `OK` + dependency-closed replay (XCII.564 2,
  XCII.569 1, XCII.571 1, XCII.584 1, XCII.592 4, XCII.593 1, XCII.594 6, XCII.636 1,
  XCII.649 1, XCII.668 2, XCII.682 3; XCII.583 is the
  p256k1 construction/folds receipt, not an official-eval run — the `OK` receipt is XCII.584). The
  remaining 1, `x86.bignum_madd` (the 256th), is admitted by the sealed `CheckedVerdict` (XCII.403;
  emitter-only answer XCII.438, re-run XCII.440) and is not in this counter. The historical XCII.58
  `OK` for `x86.bignum_madd` describes the answer superseded in XCII.81.
- Construction (T6.1.1): **235 generated / 44 transplanted / 0 unrecorded**. The construction column records
  origin (compiler-built vs disclosed port), not textual similarity. Provenance (measured token class):
  **129 structural / 78 ported / 72 mixed**; the autonomous text-structural headline is **127**, excluding the
  one structural-provenance row whose construction is a transplant (`arm.bignum_mul_4_8`) and the
  templated x86 `bignum_madd` close.
- Accepted by operation: `add` 15, `bigendian` 12, `bitsize` 2, `cld` 2, `clz` 2, `cmadd` 1, `copy` 2, `ctd` 2, `ctz` 2, `deamont` 3, `demont` 9, `digit` 2, `digitsize` 2, `double` 12, `eq` 2, `even` 2, `fromlebytes` 2, `ge` 3, `gt` 3, `half` 10, `iszero` 2, `le` 3, `littleendian` 12, `lt` 3, `madd` 2, `mod` 15, `modadd` 2, `moddouble` 2, `modoptneg` 2, `modsub` 2, `montmul` 13, `montsqr` 9, `mul` 13, `muladd10` 1, `mux` 6, `neg` 12, `nonzero` 6, `odd` 2, `of` 2, `optadd` 2, `optneg` 11, `optsub` 2, `pow2` 2, `shl` 2, `shr` 2, `sqr` 13, `sub` 15, `tolebytes` 2, `triple` 15, `word` 14.
- Coverage: **279/898 = 31.07%** ledger-accepted (counter 1); **278/279** accepted rows have a
  documented official-evaluator `OK` run (counter 2; the one exclusion is the sealed
  `x86.bignum_madd` close). The ledger is consistent with `coverage-summary.json` and the verdict
  CSVs; `tests/axis_a_ledger.rs` checks the ledger against the verdict-CSV union, which includes
  the historical XCII.58 `OK` line for the superseded `x86.bignum_madd` answer and therefore is not
  identical to counter 2.
- **Solver split:** 210 of 279 are solver-free; 69 are solver-assisted.

## Status vocabulary

Three statuses appear today: `official_accepted` (the current tree emits the answer and it is
admitted to the ledger, i.e. counter 1; 278 of the 279 rows rest on an official-evaluator `OK`
receipt and `x86.bignum_madd` rests on a sealed `CheckedVerdict`), `superseded` (the official
evaluator accepted it, but the current tree can no longer emit it), and `unsupported`. A
`superseded` row is never counted as accepted; it records a real historical `OK` that no longer
describes the shipped compiler. No row is currently `superseded`.

## Regeneration

Every aggregate is recomputed from `coverage.csv` by the deterministic XCII.763 refresh script
(see `research/receipts/xcii763-release-0.5.7-prep.md`); no aggregate is hand-edited. The historical `coverage.csv` derivation from `problems.json` and the verdict CSVs is recorded
in the XCII.1 receipt.

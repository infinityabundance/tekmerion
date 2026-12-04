# Axis A — 898-task coverage ledger

- **Corpus:** s2n-bignum-bench v1.1, `functional_correctness` only. **898 tasks** (ARM 463, x86 435).
- **Source of verdicts:** the union of the frozen official-evaluator receipt CSVs under `research/receipts/`
  (`xcii1-official-eval-48.csv` through `xcii85-official-eval-add.csv`; see the `source`
  field of `coverage-summary.json` for the list). The first 48 came from one frozen run (`SUMMARY OK,48`)
  whose answers were generated from the compiler tree at `0f8f680` (the generation commit named in
  `research/receipts/xcii5-provenance-reconciliation.md`); each later receipt names the run that
  produced its verdicts.
- **Generated:** from `.bench/s2n-bignum-bench/problems.json` + the verdict CSVs. Totals are derived
  from the ledger, never hand-typed.

## Files

| file | contents |
|---|---|
| `coverage.csv` | 898 rows: `task,arch,op,family,status,solver,provenance,construction`. `status` ∈ {`official_accepted`, `superseded`, `unsupported`}. `superseded` marks an answer the official evaluator once accepted but the current tree can no longer emit; it is not counted as accepted. `construction` is empty for non-accepted rows and otherwise `generated:<receipt>`, `transplanted:<receipt>` or `unrecorded` (T6.1.1; derivation in `research/receipts/xcii65-shift-close.md` §12 and `research/receipts/xcii67-shr-add-sub.md`). |
| `coverage-summary.json` | machine-readable totals (total, per-arch accepted/unsupported). |
| `coverage-by-family.csv` | `family,total,accepted,superseded,unsupported` (family is the curve token, or empty for a generic routine with no curve suffix). |
| `coverage-by-op.csv` | `op,total,accepted,superseded,unsupported` where `op` is the first routine token after `bignum_` (an operation such as `mul`/`montmul`/`sqr`, or a curve prefix such as `p521`/`edwards25519` for curve-named routines). Sums to 898/248 accepted + 2 superseded. |

## State (derived)

- Total **898**; ARM 463, x86 435.
- Official accepted **248** (ARM 118, x86 130); **superseded 2** (`arm`/`x86` `bignum_madd`, XCII.81: the current tree refuses the madd close); unsupported **648**. Accepted + superseded + unsupported = 898.
- Construction (T6.1.1): **204 generated / 44 transplanted / 0 unrecorded**. The construction column records
  origin (compiler-built vs disclosed port), not textual similarity. Provenance (measured token class):
  **115 structural / 71 ported / 62 mixed**; the autonomous text-structural headline is **114**, excluding the
  one structural-provenance row whose construction is a transplant (`arm.bignum_mul_4_8`).
  The four shift tasks (`shl_small` ×2, XCII.65; `shr_small` ×2, XCII.67) are compiler-generated, with high
  textual similarity (0.975–0.988) to the upstream proofs because the statement and the prelude lemmas force
  the same word-level facts. `arm.bignum_add` is the first **generic variable-length** arithmetic close,
  generated from the decoded plan, with the single-limb transition proved inline; `arm.bignum_sub` remains
  open at `InductiveStep(main)`.
- Accepted by operation: `triple` 15, `word` 14, `montmul` 13, `mul` 13, `sqr` 13, `add` 13,
  `bigendian` 12, `double` 12, `littleendian` 12, `neg` 12, `sub` 12, `half` 10, `montsqr` 9,
  `mod` 8, `optneg` 8, `mux` 6, `nonzero` 6, `ge` 3, `gt` 3, `le` 3, `lt` 3, `bitsize` 2,
  `cld` 2, `clz` 2, `copy` 2, `ctd` 2, `ctz` 2, `digit` 2, `digitsize` 2, `eq` 2, `even` 2,
  `fromlebytes` 2, `iszero` 2, `modadd` 2, `moddouble` 2, `modoptneg` 2, `modsub` 2, `odd` 2,
  `of` 2, `optadd` 2, `optsub` 2, `pow2` 2, `tolebytes` 2, `shl` 2, `shr` 2. (`madd` previously showed 2;
  both are now `superseded` and are not counted.)
- Coverage: 248/898 = **27.62%**. Consistent with `coverage-summary.json` and the verdict CSVs: the ledger's
  accepted ∪ superseded set equals the union of the CSVs' `OK` sets (checked by `tests/axis_a_ledger.rs`).

## Status vocabulary

Three statuses appear today: `official_accepted` (the current tree emits the answer and the official
evaluator accepted it), `superseded` (the official evaluator accepted it, but the current tree can no longer
emit it), and `unsupported`. A `superseded` row is never counted as accepted; it records a real historical
`OK` that no longer describes the shipped compiler. As mechanisms land, the ledger will carry the finer
states the operation plan specifies (`UNATTEMPTED`, `UNSUPPORTED_CERTIFICATE`, `MISSING_INVARIANT`,
`GENERATION_FAILED`, `PROOF_OPEN`, `COUNTERMODEL`, `RESOURCE_EXHAUSTED`, `STATEMENT_MISMATCH`,
`EVALUATOR_REJECTED`, `LOCAL_ACCEPTED`, `REGRESSION`, …) in separate fields from acceptance. The current
file is the honest three-state baseline; it is not claimed to be the final schema.

## Regeneration

```
ACC=$(mktemp); tr -d '\r' < research/receipts/xcii1-official-eval-48.csv | grep ',OK$' | cut -d, -f1 | sort > "$ACC"
jq -r --rawfile accf "$ACC" '
  [ to_entries[] | select(.value.category|test("functional_correctness"))
    | .key as $k | ($k|split(".")) as $p
    | ($p[1]|ltrimstr("bignum_")|split("_")) as $of
    | {task:$k, arch:$p[0], op:$of[0], family:($of[1:]|join("_")),
       status:(if (($accf|split("\n"))|index($k)) then "official_accepted" else "unsupported" end)} ]
  | sort_by(.arch,.op,.family)
  | (["task","arch","op","family","status"]|@csv), (.[]|[.task,.arch,.op,.family,.status]|@csv)
' .bench/s2n-bignum-bench/problems.json > research/axis-a/coverage.csv
```

That snippet is the historical XCII.1 derivation of the `task,arch,op,family,status` columns
(it names only the first verdict CSV). Later cycles add the `solver` and `provenance` columns
from their own receipts and verdict CSVs; `coverage-summary.json`, `coverage-by-op.csv` and
`coverage-by-family.csv` are recomputed from the current ledger, never hand-edited.

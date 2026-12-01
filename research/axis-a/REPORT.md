# Axis A — 898-task coverage ledger

- **Corpus:** s2n-bignum-bench v1.1, `functional_correctness` only. **898 tasks** (ARM 463, x86 435).
- **Source of verdicts:** `research/receipts/xcii1-official-eval-48.csv` — one frozen official evaluator
  run (`SUMMARY OK,48`). The answers were generated from the compiler tree at `0f8f680` (the generation
  commit named in the receipt); the run and its receipt were committed as `bd5037f`. `git diff 0f8f680
  bd5037f -- src/ tools/` is empty, so the two commits emit byte-identically and there is no ambiguity in
  which compiler produced the 48 answers. Reconciled 2026-12-01 (see `research/receipts/xcii5-provenance-reconciliation.md`).
- **Generated:** from `.bench/s2n-bignum-bench/problems.json` + the verdict CSV. Totals are derived from the
  ledger, never hand-typed.

## Files

| file | contents |
|---|---|
| `coverage.csv` | 898 rows: `task,arch,op,family,status`. `status` ∈ {`official_accepted`, `unsupported`}. |
| `coverage-summary.json` | machine-readable totals (total, per-arch accepted/unsupported). |
| `coverage-by-family.csv` | `family,total,accepted,unsupported` (family is the curve token, or empty for a generic routine with no curve suffix). |
| `coverage-by-op.csv` | `op,total,accepted,unsupported` where `op` is the first routine token after `bignum_` (an operation such as `mul`/`montmul`/`sqr`, or a curve prefix such as `p521`/`edwards25519` for curve-named routines). Sums to 898/48. |

## State (derived)

- Total **898**; ARM 463, x86 435.
- Official accepted **48** (ARM 24, x86 24); unsupported **850**.
- Accepted by operation: `add` 12, `sub` 12, `neg` 12, `double` 12.
- Coverage: 48/898 = **5.35%**. Consistent with `coverage-summary.json` and the verdict CSV (the ledger's
  accepted set equals the CSV's `OK` set, checked by `diff`).

## Status vocabulary

Only two statuses appear today because exactly two facts are known per task: official acceptance (from the
evaluator) or unsupported. As mechanisms land, the ledger will carry the finer states the operation plan
specifies (`UNATTEMPTED`, `UNSUPPORTED_CERTIFICATE`, `MISSING_INVARIANT`, `GENERATION_FAILED`,
`PROOF_OPEN`, `COUNTERMODEL`, `RESOURCE_EXHAUSTED`, `STATEMENT_MISMATCH`, `EVALUATOR_REJECTED`,
`LOCAL_ACCEPTED`, `REGRESSION`, …) in separate fields from acceptance. The current file is the honest
two-state baseline; it is not claimed to be the final schema.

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

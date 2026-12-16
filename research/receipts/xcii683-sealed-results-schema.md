# XCII.683 — sealed results schema: `emitted` + separate `kernel_verdict` (T11.110.2)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `32490c0`
- **Scope:** Rename the emitter-only success outcome from `proved` to `emitted`
  in `tools/sealed_bench.py`, add a separate `kernel_verdict` column/field, and
  publish a normalized companion for the reserve2 results without modifying any
  historical sealed-results CSV or historical receipt.

## 1. Immutability of historical sealed results

Hashes before and after this work (both files byte-identical throughout):

```
11373215041b6d4a374790476ab0abc0bfc43563f618a3f8fca3077492aadd7a  research/sealed/reserve2/sealed-results.csv
44ad6c8e3030d3176ab76a63386dfa671d979f9c9a0cd09163048a47640996ca  research/sealed/reserve1/sealed-results.csv
```

`research/sealed/reserve2/sealed-results.csv` remains the immutable XCII.679
artifact; no historical receipt was edited.

## 2. Tool changes

- `tools/sealed_bench.py`
  - `EXPECTED_OUTCOME["valid"] = "emitted"`.
  - `OBSERVED_OUTCOMES = ("emitted", "refused", "crashed")`.
  - `classify()` returns `emitted` for exit 0 with a valid answer; it never
    returns `proved`.
  - New CSV column/result field `kernel_verdict` (immediately after
    `observed_outcome`), defaulting to `not-run`. Allowed values are
    `not-run`, `checked`, `residual`, `refused`.
  - Optional `--kernel-verdicts <json>` mapping task id → `kernel_verdict`,
    validated against the allowed values and required to name only manifest
    tasks. Without it every row gets `not-run`.
  - `print_summary()` reports `emitted`/`refused`/`crashed` counts and a
    separate `SEALED_KERNEL_VERDICT` line per verdict present.
  - Docstrings state explicitly that `emitted` is not a proof and that
    `kernel_verdict` is the only field where a kernel status belongs.
- `tools/sealed_report.py`
  - Canonical outcome is `emitted`. Legacy historical CSVs that spell the same
    outcome `proved` are read through `LEGACY_OUTCOME_ALIASES = {"proved": "emitted"}`
    and normalised internally; new output JSON/Markdown uses `emitted`.
  - The generated `research/axis-a/sealed-report.json` and
    `research/axis-a/sealed-report.md` were regenerated from unchanged inputs
    (the only diff is the field/label rename; counts stay 47 targets,
    0 emitted, 47 refused, 0 crashed).
- `src/tools/emit.rs`: stale comment corrected (`emitted`, not `proved`).
- Tests updated/added: `tests/sealed_bench.rs`,
  `tests/test_sealed_report.py`, new `tests/test_sealed_bench_schema.py`.

## 3. Normalized reserve2 companion

`research/sealed/reserve2/sealed-results-normalized.csv` (new, SHA-256
`d2c33c86be24d32d7bd5264b27f23cb26fcdd49ab7e1ab1ce7202a0fb1e1e6b3`):

- all 3 rows have `expected_outcome=emitted` and `observed_outcome=emitted`
  (mapping: legacy `proved` = `emitted`);
- `kernel_verdict=residual` for all 3 rows, sourced from
  `research/receipts/xcii680-reserve2-kernel-check.md` (all three kernel checks
  left `===RESIDUAL===` and produced no kernel verdict);
- `correct=true`, all digests, durations, exit codes and `detail` are copied
  verbatim from the original.

`research/sealed/reserve2/README.md` explains that the original is the
immutable XCII.679 artifact and the normalized file is the current reader view.

## 4. Verification

Exact commands and outputs are recorded in
`research/receipts/xcii683-validation.md`. No future sealed_bench row can print
`proved`; legacy historical files remain readable.

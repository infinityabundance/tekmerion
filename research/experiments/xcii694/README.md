# XCII.694 — production Montgomery-multiplication classification (outcome B)

This directory holds the deterministic classifier and outputs for T11.111.4
(transfer of the width-general dev-corpus Montgomery multiplication constructor
to production benchmark rows).

## Files

- `experiment_xcii694_classify_montmul_rows` (native; `src/tools/montmul_classify.rs`;
  Python prototypes `classify_montmul_rows.py` and `test_classifier.py` retired
  in `research/rust-port-deletions.json`) — deterministic classifier over all 80
  unsupported `coverage.csv` rows whose op is `montmul`, `montsqr`, `amontmul`
  or `amontsqr`.  It reads only public queries/objects and committed ledgers /
  witness records, runs the existing frozen `target/release/emit` /
  `emit_x86` with `--mode answer`, and records the exact refusal message, route
  reasons, decoded plan (if any), missing relation and same-shape witness
  status per row.
- `classification.json` — full per-row records, witness validation, summary
  counts and dev-constructor search result (deterministic, no timestamp).
- `classification.csv` — one-row-per-task table.

## Reproduce

```sh
cargo test --offline --test t11_131_7g_experiments_batch2
target/debug/experiment_xcii694_classify_montmul_rows --check
```

The native tests cover determinism (full byte-identical rebuild),
scope/refusal distribution, fail-closed witness validation, query/object
resolution units and the proof-open guard. No human proof is opened; the
native classifier refuses `/proofs/`, `.ml`, `.bench/ml_files` and
`s2n-bignum-bench` paths.

## Result

Outcome **B**: 0 of 80 rows emit; 8 are held-out policy refusals; the remaining
72 are named structural/parse/close refusals across 12 refusal tokens.  No
unsupported production row decodes to the dev synthetic unrolled schoolbook
word-carry constant-modulus layout, and no row has a valid same-shape
kernel-checked constructor witness.  No source code or canonical coverage cell
was changed.

# Reserve 2 results — original and normalized views

`sealed-results.csv` is the **immutable** historical artifact written by the
XCII.679 reserve2 jailed run (receipt `research/receipts/xcii679-reserve2-run.md`).
Its SHA-256 is:

```
11373215041b6d4a374790476ab0abc0bfc43563f618a3f8fca3077492aadd7a  sealed-results.csv
```

It keeps the historical schema spelling `proved` for both `expected_outcome`
and `observed_outcome`, which meant only that the frozen emitter emitted an
answer. It does **not** mean the kernel proved the target.

`sealed-results-normalized.csv` is the current reader view (T11.110.2). It is
derived from the original with a pure field mapping and no outcome changes:

- `expected_outcome`: `proved` → `emitted`
- `observed_outcome`: `proved` → `emitted`
- new `kernel_verdict` column: `residual` for all three rows, sourced from
  `research/receipts/xcii680-reserve2-kernel-check.md` (the three kernel checks
  left a residual and produced no kernel verdict)
- every other field (`correct`, digests, timings, `detail`) is copied verbatim

Its SHA-256 is:

```
d2c33c86be24d32d7bd5264b27f23cb26fcdd49ab7e1ab1ce7202a0fb1e1e6b3  sealed-results-normalized.csv
```

`emitted` is an emitter answer, not a proof. A kernel status belongs only in
`kernel_verdict` (default `not-run` for a `tools/sealed_bench.py` run that did
not execute a kernel). See `research/receipts/xcii683-sealed-results-schema.md`.

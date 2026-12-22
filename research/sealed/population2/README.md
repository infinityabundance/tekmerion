# Sealed population 2 (XCII.526 selection, XCII.527 run)

This directory holds a **fresh, deterministic selection** produced after the
12-target pilot in `research/sealed/targets.json` became development-exposed.
It does **not** replace or modify the frozen pilot.

- `targets.json` — selection manifest, 35 targets (18 ARM + 17 x86, 7 ops).
  SHA-256 `46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016`
  (reproduced byte-identically).
- `queries.json` + `queries/` — 35 queries, all `status: extracted`,
  `source: "problems.json#query"` (the verbatim `.bench/problems.json` `query`
  field; the proof was never opened). `{targets: 35, extracted: 35, absent: 0}`;
  `problems_sha256`
  `74f314445fa5f579d18b03e73c167ea0ca56e0581e26add8a11d8d077f7ea8d4`.
  SHA-256 of `queries.json`:
  `279a37fdac20924b49dcadceca0622865ad53b109323ef5ceaac76345fc3fe56`.
- `harness-manifest.json` — 35 `valid` tasks, `synthetic: false`. SHA-256
  `6d345fab10b63ec9092a089fcb64b6db2462663258aa887c8a76ebdc3ad48919`
  (reproduced twice).
- `sealed-refusals.{json,md}` — typed-refusal census for the run.
- `census_compiler.sh` — adds the required `cap.sh --timeout 900 8G` around each
  census engine call.
- `sealed_population2_build_artifacts` (native; retired `build_artifacts.py`) — a thin path adapter that runs the unchanged
  native `extract_sealed_queries` (with `--query-from-problems`) and
  native `make_sealed_manifest` against this directory.
- `control-count17/` — the second-count control from XCII.526 (historical).

The harness run itself wrote
`research/axis-a/sealed-results-population2.csv` (35 rows).

**Outcome (XCII.527):** 0 proved / 35 refused / 0 crashed. The refusals are
18 registry, 1 close, 3 structure, and 13 unclassified — 9 of those are the
in-repo emitter's held-out-marker identifier guard (`"25519"`/`"sm2"`), not a
structural evaluation. `proved` means an answer was emitted, not a checked
theorem; none was emitted. XCII.337 labels the 7 ops as family-transfer /
accepted-family, so this is **not** a strict-blind population.

See `research/receipts/xcii526-sealed-population2.md` (selection) and
`research/receipts/xcii527-sealed-population2-run.md` (query source + run) for
the full record.

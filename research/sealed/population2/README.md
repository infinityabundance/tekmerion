# Sealed population 2 (XCII.526)

This directory holds a **fresh, deterministic selection** produced after the
12-target pilot in `research/sealed/targets.json` became development-exposed.
It does **not** replace or modify the frozen pilot.

- `targets.json` — selection manifest, 35 targets (18 ARM + 17 x86, 7 ops).
  SHA-256 `46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016`
  (reproduced byte-identically on a second run).
- `queries.json` — query separation for exactly that selection:
  `{targets: 35, extracted: 0, absent: 35}`. SHA-256
  `a4d18b51d7f8e33533374a9800957c0bd4de883052b6618580a5236fd361279d`.
- `build_artifacts.py` — a thin path adapter that runs the unchanged
  `tools/extract_sealed_queries.py` and `tools/make_sealed_manifest.py` against
  this directory (the shipped tools hardcode the frozen-pilot paths).
- `control-count17/` — a second candidate count (17 + 17 = 34) used only to show
  that the manifest builder's refusal is not count-specific.

There is **no `harness-manifest.json`**: the manifest builder refuses because
`queries.json` has 0 extracted queries for 35 targets. None of the 35 targets
has an already-retrieved `.bench/*/<task>/query.txt`, and no query was taken
from a proof file or staged from `.bench/problems.json`. The population cannot
be evaluated until a separate, sanctioned retrieval step populates those query
files.

See `research/receipts/xcii526-sealed-population2.md` for the full record,
counts, verbatim refusals, and the honest boundary.

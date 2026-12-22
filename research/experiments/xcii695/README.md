# XCII.695 — Montgomery proof-construction scaling curve and optimisation

T11.109.8. This directory holds the deterministic scaling analysis and the
phase-local memory optimisation experiment for the width-general Montgomery
multiplication development-corpus constructor (widths 4..9; no coverage or
synthesis claim).

## Files

- `experiment_xcii695_scaling` (native; Python prototype `scaling.py` retired in
  `research/rust-port-deletions.json`) — deterministic scaling tool; reads
  committed receipts XCII.637/XCII.638, stored `.bench` run logs
  (paths/digests recorded) and the tracked constructor, and fits log-log
  exponents.
- `scaling.json`, `scaling.md` — per-width peak RSS/cap/verdict/answer sha256,
  constructor answer bytes/lines, generated power/digit/prod block sizes,
  pin/round/cell/derived-term counts, fits and missing-data limits.
- `constructor-timing.json` — measured constructor wall-clock generation time
  (host-dependent; sizes are deterministic and in `scaling.json`).
- `experiment_xcii695_optimisation` (native; Python prototype `optimisation.py`
  retired in `research/rust-port-deletions.json`) — deterministic report for
  the `--variant opt` memory optimisation: regenerates the opt answers, checks
  they match the stored kernel-checked logs, and extracts before/after peaks,
  verdict lines and width-5 phase probes.
- `optimisation.json`, `optimisation.md` — before/after kernel-check evidence.
- `README.md` — this file.

## Reproduce

```sh
target/debug/experiment_xcii695_scaling --check
target/debug/experiment_xcii695_scaling --timing
target/debug/experiment_xcii695_optimisation --check
cargo test --offline --test t11_131_7h_experiments_batch3
cargo test --offline --test t11_131_6a_corpus_sealed_tools
```

## Result

Baseline peak RSS (widths 4..9): 330,388 / 513,564 / 832,748 / 1,325,380 /
2,067,204 / 3,274,308 kB; empirical log-log slope over widths 4..9 is
2.828396 (local exponent rises to 3.90 at 8→9).  The tracked `--variant opt`
phase-local pruning closed with `CheckedVerdict` (hyp=0, frees=0) at widths
4, 5 and 6: peak RSS 350,876 kB at n=4 (fresh committed-lib baseline
361,844 kB), 465,024 kB at n=5 (baseline 513,564 kB; fresh baseline
509,376 kB), and 706,480 kB at n=6 (baseline 832,748 kB, −15.16%).
Widths 7–9 were not run for the opt variant in this task.

The committed base constructor answers are unchanged; the optimisation is a
separate `--variant opt` in the native `dev_corpus_mont_gen_tactics`
(`src/bin/dev_corpus_mont_gen_tactics.rs`; the Python prototype
`research/dev-corpus/mont/gen_tactics.py` is retired in
`research/rust-port-deletions.json`).
No human proof or locked path was opened; no coverage/synthesis claim is made.

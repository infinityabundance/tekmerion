# FRF diagnostic calibration

Exploration-plane data. This is not a kernel verdict and does not establish any theorem.
The machine-readable record is `research/forensics/calibration.json`.

## What is measured

FRF retrieves prior failures at a **coarse family level** and then discriminates at the
**fine cause** level. Calibration measures whether a coarse match actually predicts a
transferable repair.

| metric | definition |
|---|---|
| `diagnostic_precision` | fine-level transfers / coarse-level matches |
| `repair_success_rate` | repairs that close the obligation / repairs attempted |
| `causal_localisation_accuracy` | cases where the diagnosed cause was the actual repair target / cases diagnosed |
| `unnecessary_repairs` | repairs attempted that did not change the outcome |
| `cost_avoided` | primitive inferences saved by transferring a prior repair vs searching from scratch |

## Current baseline (n = 1)

| item | value |
|---|---|
| coarse matches | 1 |
| fine transfers | 0 |
| diagnostic precision | 0.0 |
| repairs attempted | 1 |
| repairs succeeded | 0 |
| repair success rate | 0.0 |
| unnecessary repairs | 1 |
| causal localisation accuracy | not measured |
| cost avoided | not measured |

The single entry is XCII.248: the XCII.8 P-521 signed-overflow obstruction and the `madd`
carry obstruction share the coarse family "disconnected arithmetic boundary variable", but the
fine causes differ (a lost flag equivalence vs a `sum_s2 : ?word` type under-constraint), so the
historical repair did not transfer. It is recorded as one **coarse-level false positive**.

## Why this matters

A coarse match whose fine cause differs is the signal that the fingerprint needs a finer
discriminator. XCII.248 is what motivated adding a typed-provenance / instantiation-checking
dimension to the diagnosis rather than relying on fact-retention tracing alone. One sample is not
an estimate of precision; it is the first data point of a metric that needs more transfers to mean
anything.

# XCII.508 — sealed refusals in the declared capability dependency graph

- **Generated file.** `out/refusal.json` and this document are emitted by the scheduler; neither is hand-edited.
- **Label.** `declared_refusal_capability_map`. The refusal-to-capability map is **declared, not measured**: it is a reviewable hypothesis, not evidence that a capability closes a refusal.
- **Status.** Diagnostics only. It changes no coverage, admits no proof and infers zero impossibilities. The pilot remains **0/12 (unchanged)**.

## Reproduce

```
python3 dev/research_scheduler/schedule.py --coverage coverage.csv --summary summary.json --by-op by_op.csv --by-family by_family.csv --failures failures --priors priors.json --capabilities capabilities.json --out out/schedule.json --markdown out/schedule.md --hypergraph --hypergraph-out out/hypergraph.json --hypergraph-markdown out/hypergraph.md --refusal-graph --refusal-capabilities refusal_capabilities.json --sealed-refusals sealed_refusals.json --refusal-graph-out out/refusal.json --refusal-graph-markdown out/refusal.md --refusal-only
```

Content hash of `out/refusal.json`:

```
sha256(out/refusal.json) = 0052a4e5d27b22562f2eaed055fbd323f1c04e97b70ef554d0486b3cbe1c5930
```

## 1. Declared refusal-to-capability rules

Each rule matches on the refusal's reported `stage` and a fixed set of substrings of its verbatim reason. A registry rule resolves the refused task's operation through `capabilities.json`; an operation not declared there is left `unmapped`, never guessed.

| rule | stage | reason contains | mapping | rationale |
|---|---|---|---|---|
| `structure-madd` | `structure` | `bignum_madd` | `alpha` | named multiplication routine |
| `close-div` | `close` | `div_exact` | `beta` | named division residual |
| `registry-operation` | `registry` | `not a bignum` | operation -> `capabilities.json` | resolve declared op |

## 2. The 4 sealed refusals, mapped exactly once

| task | stage | capability | mapping basis | reason (verbatim) |
|---|---|---|---|---|
| `T1` | `structure` | `alpha` | stage+reason rule 'structure-madd' declares 'alpha' for stage 'structure' | cannot derive family for bignum_madd object |
| `T3` | `close` | `beta` | stage+reason rule 'close-div' declares 'beta' for stage 'close' | needs div_exact long division |
| `T5` | `emit` | `unmapped` | no declared stage+reason rule matches this refusal | unspecified emit refusal |
| `T99` | `registry` | `unmapped` | registry rule 'registry-operation' could not resolve an operation | routine is not a bignum task |

## 3. Per-capability gaps (declared, not measured)

*Declared unsupported tasks unlocked* is the scheduler's primary `R` for the capability (its own declared blocked tasks). *Shared leverage* is the count from the declared prerequisite hypergraph and overlaps between capabilities, so leverage sets do not sum to a total.

| capability | sealed refusals | declared unsupported tasks unlocked | shared leverage tasks | declared prerequisites |
|---|---:|---:|---:|---|
| `alpha` | 1 | 2 | 3 | — |
| `beta` | 1 | 1 | 1 | `alpha` |

## 4. Unmapped refusals

| task | stage | why unmapped |
|---|---|---|
| `T5` | `emit` | No declared refusal-to-capability rule matches stage 'emit' and this reason pattern; left unmapped rather than guessed. |
| `T99` | `registry` | The refused task is not present in coverage.csv, so its operation cannot be resolved; left unmapped rather than guessed. |

## 5. Counts and reconciliation

| Quantity | Value |
|---|---:|
| Sealed refusals | 4 |
| Mapped refusals | 2 |
| Unmapped refusals | 2 |
| Distinct refusal tasks | 4 |
| Accounted exactly once | yes |
| Capabilities touched | 2 |
| Declared unlocked task total (disjoint subset) | 3 |
| Scheduler unsupported total | 4 |
| Capability-mapped tasks | 3 |
| Capability-unmapped tasks | 1 |
| Mapped + unmapped | 4 |
| Reconciles to scheduler unsupported | yes |

The reconciliation is the scheduler's own declared mapping: 3 capability-mapped tasks plus 1 unmapped task(s) equal the 4 unsupported benchmark tasks. The 3 unlocked tasks above are the subset covered by the capabilities the sealed refusals touch; they are not claims that those tasks would be proved.

## 6. Lifecycle boundary (T11.90.9)

dev/assurance_lifecycle is a development model of the lifecycle, not a second admission authority. Production admission remains tools/evidence_dimensions.py and the checker verdict. It must not be connected as a competing source of assurance truth.

| boundary | state |
|---|---|
| `dev/assurance_lifecycle` role | development model |
| second admission authority | no (`not_a_second_admission_authority=true`) |
| production admission | tools/evidence_dimensions.py and the checker verdict |
| competing source of assurance truth | forbidden (`must_not_be_connected_as_a_competing_source=true`) |

## 7. Honest label

The refusal-to-capability map and every per-capability count here are **declared, not measured**. No experiment establishes that implementing a capability closes a refusal, and no proof is claimed. This is diagnostics only; the sealed pilot remains 0/12. No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or frozen file is changed. No network, cargo or HOL run is involved.

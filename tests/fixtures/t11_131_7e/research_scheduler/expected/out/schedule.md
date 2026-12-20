# XCII.472 — deterministic research scheduler (T11.81.9 / T11.86.3.3–.5)

- **Generated file.** This document and `out/schedule.json` are emitted by the scheduler; neither is hand-edited.
- **Status.** Development tool, advisory only. It does **not** change coverage, does **not** admit a proof, and infers **zero** certified impossibilities.
- **Inputs.** Measured coverage CSV and failure store; every prior is labelled **uncalibrated prior**.

## Reproduce

```
python3 dev/research_scheduler/schedule.py --coverage coverage.csv --summary summary.json --by-op by_op.csv --by-family by_family.csv --failures failures --priors priors.json --capabilities capabilities.json --out out/schedule.json --markdown out/schedule.md --hypergraph --hypergraph-out out/hypergraph.json --hypergraph-markdown out/hypergraph.md --refusal-graph --refusal-capabilities refusal_capabilities.json --sealed-refusals sealed_refusals.json --refusal-graph-out out/refusal.json --refusal-graph-markdown out/refusal.md
```

Content hash of `out/schedule.json`:

```
sha256(out/schedule.json) = 3b68abd7d4ca6f6070e35b5356b272394e7bd3473dcfe90683d79acf1048ec40
```

## 1. Formula and labels

```text
S = P * G * R * V / (C + eps)
```

`R` is measured (unsupported tasks in the cluster). `G` is measured (`distinct families x distinct architectures`). `P`, `C`, `V` and `eps` are **uncalibrated priors** from `priors.json`; they are not measurements. Ties break by larger `R`, then larger `G`, then cluster name. No timestamp, randomness or hash-order iteration enters the ranking.

| Prior | Value | Label | Source | Rationale |
|---|---:|---|---|---|
| `P` | 0.5 | **uncalibrated_prior** | fixture | neutral placeholder |
| `C` | 1.5 | **uncalibrated_prior** | fixture | neutral placeholder |
| `V` | 0.8 | **uncalibrated_prior** | fixture | neutral placeholder |
| `eps` | 1e-09 | **uncalibrated_prior** | fixture | guard placeholder |

## 2. Measured totals

| Quantity | Value | Source |
|---|---:|---|
| Coverage rows | 5 | `coverage.csv` |
| Unsupported tasks | 4 | `coverage.csv` (`status=unsupported`) |
| Official accepted | 1 | `coverage.csv` |
| arm unsupported | 2 | `coverage.csv` |
| x86 unsupported | 2 | `coverage.csv` |
| op clusters | 3 | derived |
| (op, family) subclusters | 4 | derived; sums to 4 tasks |
| empty-family unsupported tasks | 0 | labelled `(unassigned)` |

The cluster task sum is **4**, equal to the unsupported total; `coverage-summary.json` is checked at load time and a mismatch is a refusal.

## 2b. Capability-level ranking (T11.87.4)

The capability map is declared in `capabilities.json` (schema `tekmerion-research-capabilities/v1`, label `declared_capability_map`). It groups the unsupported operations into mathematical capabilities. An operation is assigned only where the map records a `source` and `rationale`; an operation whose name does not identify one mathematical capability is listed as `unmapped` with a reason and is not scored. Both rankings are emitted in `out/schedule.json`.

| Quantity | Value |
|---|---:|
| Capabilities | 2 |
| Mapped operations | 2 |
| Unmapped operations (explicit) | 1 |
| Mapped tasks | 3 |
| Unmapped tasks | 1 |
| Total tasks | 4 |
| Unsupported tasks | 4 |

Reconciliation: mapped tasks **3** + unmapped tasks **1** = **4**, equal to the unsupported total **4** (checked at load time).

### Declared capability map

| capability | ops | source | rationale |
|---|---|---|---|
| `alpha` | `madd` | fixture | multiplication placeholder |
| `beta` | `cdiv` | fixture | division placeholder |
| `unmapped` | `copy` (1 task(s)) | — | synthetic unmapped operation |

### Top 10 capabilities by score

| rank | capability | R | ops | families | archs | G | P | C | V | Score | rare | failure verdict |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| 1 | `alpha` | 2 | 1 | 2 | 2 | 4 | 0.5 | 1.5 | 0.8 | 2.133333 | false | no_recorded_failure |
| 2 | `beta` | 1 | 1 | 1 | 1 | 1 | 0.5 | 1.5 | 0.8 | 0.266667 | true | no_recorded_failure |

`G` at capability level is measured as `distinct_ops x distinct_families x distinct_architectures`; `R` is the blocked task count. `P`, `C`, `V` and `eps` are the same **uncalibrated_prior** values used by the operation ranking.

### Capability exploration quota

The same quota is reused: rare capabilities are those at or below **1** tasks (the lowest 50% by count; ties included: 1 capabilities). The shortlist is **2** with **50% = 1** reserved slot(s).

Result: 1 rare slot(s) reserved; 1 rare capabilities in the shortlist; quota satisfied: **true**.

| # | Capability | rank | R | G | score | rare | reason |
|---:|---|---:|---:|---:|---:|---|---|
| 1 | `alpha` | 1 | 2 | 4 | 2.133333 | false | score_rank |
| 2 | `beta` | 2 | 1 | 1 | 0.266667 | true | exploration_quota |

### Full capability ranking (all 2 capabilities)

| rank | capability | R | ops | families | architectures | arch_n | G | P | C | V | eps | Score | rare |
|---:|---|---:|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---|
| 1 | `alpha` | 2 | 1 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.5 | 0.8 | 1e-09 | 2.133333 | false |
| 2 | `beta` | 1 | 1 | 1 | x86 | 1 | 1 | 0.5 | 1.5 | 0.8 | 1e-09 | 0.266667 | true |

Every capability row's `P`, `C`, `V` and `eps` carry the **uncalibrated_prior** label. `R`, `distinct_ops`, `family_spread`, `architecture_spread` and `G` are measured from `coverage.csv`. No capability is removed because of an empirical failure; `scheduler_inferred_impossibilities` is 0 for every capability.

## 3. Exploration quota

Rare clusters are those whose measured task count is at or below **1** (the lowest 50% of clusters by count; ties included: 2 clusters). The shortlist size is **2** and the reserved quota is **50% = 1 slot(s)**. The top 1 slots go to the highest score; rare clusters outside that base are then taken in score order, so frequency cannot starve them.

Result: 1 rare slots were reserved; 1 rare clusters are in the shortlist; quota satisfied: **true**.

### Selected shortlist

| # | Cluster | rank | R | G | Score | rare | reason |
|---:|---|---:|---:|---:|---:|---|---|
| 1 | `madd` | 1 | 2 | 4 | 2.133333 | false | score_rank |
| 2 | `cdiv` | 2 | 1 | 1 | 0.266667 | true | exploration_quota |

### Top 15 by score

| rank | Cluster | R | families | archs | G | P | C | V | Score | rare | failure verdict |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| 1 | `madd` | 2 | 2 | 2 | 4 | 0.5 | 1.5 | 0.8 | 2.133333 | false | no_recorded_failure |
| 2 | `cdiv` | 1 | 1 | 1 | 1 | 0.5 | 1.5 | 0.8 | 0.266667 | true | no_recorded_failure |
| 3 | `copy` | 1 | 1 | 1 | 1 | 0.5 | 1.5 | 0.8 | 0.266667 | true | no_recorded_failure |

## 4. Full ranking (all 3 op clusters)

| rank | Cluster | R | families | architectures | arch_n | G | P | C | V | eps | Score | rare | labels |
|---:|---|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---|---|
| 1 | `madd` | 2 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.5 | 0.8 | 1e-09 | 2.133333 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 2 | `cdiv` | 1 | 1 | x86 | 1 | 1 | 0.5 | 1.5 | 0.8 | 1e-09 | 0.266667 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 3 | `copy` | 1 | 1 | arm | 1 | 1 | 0.5 | 1.5 | 0.8 | 1e-09 | 0.266667 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |

The exact family lists and per-family task counts for every op cluster, plus the complete 4-entry `(op, family)` view, are in `out/schedule.json` under `family_subclusters`; both views sum to 4 tasks.

Every row's `P`, `C`, `V` and `eps` carry the **uncalibrated_prior** label; `R` and `G` are measured from `coverage.csv`.

## 5. Failure awareness

Failure-store counts: 0 event(s), 0 diagnoses, 0 link(s) (0 established), 0 negative-knowledge entr(ies). Certified impossibilities: **0**. Impossibilities inferred by the scheduler: **0**.

Empirical negative knowledge with `may_exclude_in_its_domain=false` is preserved as empirical only; it never excludes a cluster and is never phrased as impossibility. Events are matched by the task id before the first `/` in the attempt, so an event about an accepted sibling task is still reported under its op; the event's task status is shown beside it and is never hidden.

No failure-store event mentions an unsupported cluster.

## 6. Inputs and provenance

| Input | sha256 | bytes |
|---|---|---:|
| `capability_map` | `d17a1c1d60caa230ee5f46e7daad85b98187f1bb68e4f4ef134317d132273613` | 769 |
| `coverage` | `e84baca7f7fc179cccff024d7262baf1b814c68e1457972d3cad1fd4993f6f59` | 228 |
| `coverage_by_family` | `18b89dc879b354785ce3faaef4565f2c56cf5dc86d37e535acf14bd9a6710e4b` | 34 |
| `coverage_by_op` | `e02fc29ed9a533c36fb7dc339e82bdd0dcf56bbb61d7975e9b48aca7b80892b5` | 42 |
| `coverage_summary` | `e90826d8fbcdac5e721f6bce8f4fa6680a7548942f81ff46d4d113984bead905` | 176 |
| `failure_index` | `4ace862d6b7c56fce4fedc4de84bbccb61d8bbd6b13e8dfba88019831a9c3012` | 265 |
| `failure_store` (records) | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | 0 records |
| `priors` | `5dc005cfdaab0b914d83f4b0cbe326c9fe0870d0c084ed8709cfdcde83922295` | 901 |

The failure index is additionally checked against every content-addressed record (file name must equal SHA-256 of its bytes). The `xcii464` 50-variant manifest is not read: it is a generality experiment, not coverage.

## 7. Boundary

Advisory scheduling output only. No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or frozen file is read for writes or changed. No network, cargo or HOL run is involved.

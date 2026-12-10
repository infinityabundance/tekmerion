# XCII.472 — deterministic research scheduler (T11.81.9 / T11.86.3.3–.5)

- **Generated file.** This document and `research/assessments/xcii472-schedule.json` are emitted by the scheduler; neither is hand-edited.
- **Status.** Development tool, advisory only. It does **not** change coverage, does **not** admit a proof, and infers **zero** certified impossibilities.
- **Inputs.** Measured coverage CSV and failure store; every prior is labelled **uncalibrated prior**.

## Reproduce

```
python3 dev/research_scheduler/schedule.py
```

Content hash of `research/assessments/xcii472-schedule.json`:

```
sha256(research/assessments/xcii472-schedule.json) = 80de3d69cbe5590ce305a62a74676e1a7a102f2f5297fb5ba65662d5d0d2cf58
```

## 1. Formula and labels

```text
S = P * G * R * V / (C + eps)
```

`R` is measured (unsupported tasks in the cluster). `G` is measured (`distinct families x distinct architectures`). `P`, `C`, `V` and `eps` are **uncalibrated priors** from `dev/research_scheduler/priors.json`; they are not measurements. Ties break by larger `R`, then larger `G`, then cluster name. No timestamp, randomness or hash-order iteration enters the ranking.

| Prior | Value | Label | Source | Rationale |
|---|---:|---|---|---|
| `P` | 0.5 | **uncalibrated_prior** | author-set default in dev/research_scheduler/priors.json | A neutral probability that a cluster is tractable with the current proof pipeline. It is a scheduling placeholder, not a measured success rate. |
| `C` | 1.0 | **uncalibrated_prior** | author-set default in dev/research_scheduler/priors.json | Relative cost of one cluster in cluster-task units. 1.0 makes the division neutral; no per-cluster cost measurement exists. |
| `V` | 1.0 | **uncalibrated_prior** | author-set default in dev/research_scheduler/priors.json | Uniform research value. Raising it for a cluster is a research decision and must be recorded as an override in this file. |
| `eps` | 1e-09 | **uncalibrated_prior** | author-set constant in dev/research_scheduler/priors.json | Guard in the denominator so that C = 0 cannot divide by zero. It is not a measured quantity. |

## 2. Measured totals

| Quantity | Value | Source |
|---|---:|---|
| Coverage rows | 898 | `coverage.csv` |
| Unsupported tasks | 642 | `coverage.csv` (`status=unsupported`) |
| Official accepted | 256 | `coverage.csv` |
| arm unsupported | 343 | `coverage.csv` |
| x86 unsupported | 299 | `coverage.csv` |
| op clusters | 52 | derived |
| (op, family) subclusters | 248 | derived; sums to 642 tasks |
| empty-family unsupported tasks | 57 | labelled `(unassigned)` |

The cluster task sum is **642**, equal to the unsupported total; `coverage-summary.json` is checked at load time and a mismatch is a refusal.

## 3. Exploration quota

Rare clusters are those whose measured task count is at or below **2** (the lowest 25% of clusters by count; ties included: 20 clusters). The shortlist size is **20** and the reserved quota is **20% = 4 slot(s)**. The top 16 slots go to the highest score; rare clusters outside that base are then taken in score order, so frequency cannot starve them.

Result: 4 rare slots were reserved; 4 rare clusters are in the shortlist; quota satisfied: **true**.

### Selected shortlist

| # | Cluster | rank | R | G | Score | rare | reason |
|---:|---|---:|---:|---:|---:|---|---|
| 1 | `mod` | 1 | 57 | 50 | 1424.999999 | false | score_rank |
| 2 | `edwards25519` | 2 | 54 | 30 | 809.999999 | false | score_rank |
| 3 | `montsqr` | 3 | 40 | 20 | 400.000000 | false | score_rank |
| 4 | `p521` | 4 | 48 | 16 | 384.000000 | false | score_rank |
| 5 | `p256` | 5 | 27 | 24 | 324.000000 | false | score_rank |
| 6 | `mldsa` | 6 | 22 | 28 | 308.000000 | false | score_rank |
| 7 | `montmul` | 7 | 36 | 16 | 288.000000 | false | score_rank |
| 8 | `mlkem` | 8 | 22 | 24 | 264.000000 | false | score_rank |
| 9 | `cmul` | 9 | 20 | 26 | 260.000000 | false | score_rank |
| 10 | `curve25519` | 10 | 20 | 24 | 240.000000 | false | score_rank |
| 11 | `p384` | 11 | 20 | 16 | 160.000000 | false | score_rank |
| 12 | `mul` | 12 | 19 | 16 | 152.000000 | false | score_rank |
| 13 | `sqr` | 13 | 19 | 16 | 152.000000 | false | score_rank |
| 14 | `inv` | 14 | 30 | 10 | 150.000000 | false | score_rank |
| 15 | `sm2` | 15 | 16 | 16 | 128.000000 | false | score_rank |
| 16 | `demont` | 16 | 14 | 16 | 112.000000 | false | score_rank |
| 17 | `amontifier` | 33 | 2 | 2 | 2.000000 | true | exploration_quota |
| 18 | `amontmul` | 34 | 2 | 2 | 2.000000 | true | exploration_quota |
| 19 | `amontredc` | 35 | 2 | 2 | 2.000000 | true | exploration_quota |
| 20 | `amontsqr` | 36 | 2 | 2 | 2.000000 | true | exploration_quota |

### Top 15 by score

| rank | Cluster | R | families | archs | G | P | C | V | Score | rare | failure verdict |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| 1 | `mod` | 57 | 25 | 2 | 50 | 0.5 | 1.0 | 1.0 | 1424.999999 | false | no_recorded_failure |
| 2 | `edwards25519` | 54 | 15 | 2 | 30 | 0.5 | 1.0 | 1.0 | 809.999999 | false | no_recorded_failure |
| 3 | `montsqr` | 40 | 10 | 2 | 20 | 0.5 | 1.0 | 1.0 | 400.000000 | false | no_recorded_failure |
| 4 | `p521` | 48 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 384.000000 | false | no_recorded_failure |
| 5 | `p256` | 27 | 12 | 2 | 24 | 0.5 | 1.0 | 1.0 | 324.000000 | false | no_recorded_failure |
| 6 | `mldsa` | 22 | 14 | 2 | 28 | 0.5 | 1.0 | 1.0 | 308.000000 | false | no_recorded_failure |
| 7 | `montmul` | 36 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 288.000000 | false | no_recorded_failure |
| 8 | `mlkem` | 22 | 12 | 2 | 24 | 0.5 | 1.0 | 1.0 | 264.000000 | false | no_recorded_failure |
| 9 | `cmul` | 20 | 13 | 2 | 26 | 0.5 | 1.0 | 1.0 | 260.000000 | false | no_recorded_failure |
| 10 | `curve25519` | 20 | 12 | 2 | 24 | 0.5 | 1.0 | 1.0 | 240.000000 | false | no_recorded_failure |
| 11 | `p384` | 20 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 160.000000 | false | no_recorded_failure |
| 12 | `mul` | 19 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 152.000000 | false | no_recorded_failure |
| 13 | `sqr` | 19 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 152.000000 | false | no_recorded_failure |
| 14 | `inv` | 30 | 5 | 2 | 10 | 0.5 | 1.0 | 1.0 | 150.000000 | false | no_recorded_failure |
| 15 | `sm2` | 16 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 128.000000 | false | no_recorded_failure |

## 4. Full ranking (all 52 op clusters)

| rank | Cluster | R | families | architectures | arch_n | G | P | C | V | eps | Score | rare | labels |
|---:|---|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---|---|
| 1 | `mod` | 57 | 25 | arm, x86 | 2 | 50 | 0.5 | 1.0 | 1.0 | 1e-09 | 1424.999999 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 2 | `edwards25519` | 54 | 15 | arm, x86 | 2 | 30 | 0.5 | 1.0 | 1.0 | 1e-09 | 809.999999 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 3 | `montsqr` | 40 | 10 | arm, x86 | 2 | 20 | 0.5 | 1.0 | 1.0 | 1e-09 | 400.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 4 | `p521` | 48 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 384.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 5 | `p256` | 27 | 12 | arm, x86 | 2 | 24 | 0.5 | 1.0 | 1.0 | 1e-09 | 324.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 6 | `mldsa` | 22 | 14 | arm, x86 | 2 | 28 | 0.5 | 1.0 | 1.0 | 1e-09 | 308.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 7 | `montmul` | 36 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 288.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 8 | `mlkem` | 22 | 12 | arm, x86 | 2 | 24 | 0.5 | 1.0 | 1.0 | 1e-09 | 264.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 9 | `cmul` | 20 | 13 | arm, x86 | 2 | 26 | 0.5 | 1.0 | 1.0 | 1e-09 | 260.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 10 | `curve25519` | 20 | 12 | arm, x86 | 2 | 24 | 0.5 | 1.0 | 1.0 | 1e-09 | 240.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 11 | `p384` | 20 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 160.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 12 | `mul` | 19 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 152.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 13 | `sqr` | 19 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 152.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 14 | `inv` | 30 | 5 | arm, x86 | 2 | 10 | 0.5 | 1.0 | 1.0 | 1e-09 | 150.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 15 | `sm2` | 16 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 128.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 16 | `demont` | 14 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 112.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 17 | `tomont` | 13 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 104.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 18 | `deamont` | 12 | 7 | arm, x86 | 2 | 14 | 0.5 | 1.0 | 1.0 | 1e-09 | 84.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 19 | `secp256k1` | 12 | 6 | arm, x86 | 2 | 12 | 0.5 | 1.0 | 1.0 | 1e-09 | 72.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 20 | `sha3` | 10 | 7 | arm, x86 | 2 | 14 | 0.5 | 1.0 | 1.0 | 1e-09 | 70.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 21 | `montinv` | 18 | 3 | arm, x86 | 2 | 6 | 0.5 | 1.0 | 1.0 | 1e-09 | 54.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 22 | `invsqrt` | 12 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 24.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 23 | `sqrt` | 12 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 24.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 24 | `emontredc` | 7 | 3 | arm, x86 | 2 | 6 | 0.5 | 1.0 | 1.0 | 1e-09 | 21.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 25 | `optneg` | 6 | 3 | arm, x86 | 2 | 6 | 0.5 | 1.0 | 1.0 | 1e-09 | 18.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 26 | `aes` | 13 | 2 | arm | 1 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 13.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 27 | `kmul` | 6 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 12.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 28 | `cdiv` | 4 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 8.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 29 | `madd` | 4 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 8.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 30 | `word` | 4 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 8.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 31 | `ksqr` | 3 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 6.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 32 | `modinv` | 4 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 4.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 33 | `amontifier` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 34 | `amontmul` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 35 | `amontredc` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 36 | `amontsqr` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 37 | `bitfield` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 38 | `cmadd` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 39 | `cmnegadd` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 40 | `cmod` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 41 | `coprime` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 42 | `divmod10` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 43 | `modexp` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 44 | `modifier` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 45 | `montifier` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 46 | `montredc` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 47 | `mux16` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 48 | `negmodinv` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 49 | `normalize` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 50 | `optsubadd` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 51 | `copy` | 1 | 1 | x86 | 1 | 1 | 0.5 | 1.0 | 1.0 | 1e-09 | 0.500000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 52 | `muladd10` | 1 | 1 | arm | 1 | 1 | 0.5 | 1.0 | 1.0 | 1e-09 | 0.500000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |

The exact family lists and per-family task counts for every op cluster, plus the complete 248-entry `(op, family)` view, are in `research/assessments/xcii472-schedule.json` under `family_subclusters`; both views sum to 642 tasks.

Every row's `P`, `C`, `V` and `eps` carry the **uncalibrated_prior** label; `R` and `G` are measured from `coverage.csv`.

## 5. Failure awareness

Failure-store counts: 8 event(s), 9 diagnoses, 6 link(s) (4 established), 3 negative-knowledge entr(ies). Certified impossibilities: **0**. Impossibilities inferred by the scheduler: **0**.

Empirical negative knowledge with `may_exclude_in_its_domain=false` is preserved as empirical only; it never excludes a cluster and is never phrased as impossibility. Events are matched by the task id before the first `/` in the attempt, so an event about an accepted sibling task is still reported under its op; the event's task status is shown beside it and is never hidden.

| Cluster | R | events | negative | established resolved_by | verdict |
|---|---:|---:|---:|---:|---|
| `madd` | 4 | 5 | 1 | 0 | empirical_negative_knowledge_only |
| `cmadd` | 2 | 3 | 2 | 2 | established_resolution_available |

### `madd`

Recorded failures are empirical negative knowledge only. may_exclude_in_its_domain is false: this is not an impossibility.
- event `05e23172d22c97c7` (assurance_refusal, task status `official_accepted`, logical status `not-refuted`) via `x86.bignum_madd.BIGNUM_MADD_CORRECT/strict-admission`
- event `317fe20b63c46783` (implementation_defect, task status `official_accepted`, logical status `not-refuted`) via `x86.bignum_madd.BIGNUM_MADD_CORRECT/variantA-sealed-11G`
- event `90ad1a7542b59456` (mathematical_residual, task status `unsupported`, logical status `not-refuted`) via `x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT/close`
- event `b893cbf384ffe15e` (resource_exhaustion, task status `official_accepted`, logical status `not-refuted`) via `x86.bignum_madd.BIGNUM_MADD_CORRECT/variantA-sealed-after-order-fix`
- event `fec8911586718224` (mathematical_residual, task status `unsupported`, logical status `not-refuted`) via `x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT/close-refined`
- negative knowledge `9e95b3d62d764244`: register-token order is not significance order for a renamed accumulator window (authority `empirical_strategy_failure`, may_exclude=False)

### `cmadd`

An established resolved_by edge connects recorded events in this cluster. That is a recorded mechanism, not a coverage change.
- event `0de24003b469fc87` (mathematical_residual, task status `unsupported`, logical status `not-refuted`) via `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/close-after-xcii456`
- event `2f147c56a505cd0c` (semantic_gap, task status `unsupported`, logical status `not-refuted`) via `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/lift-before-xcii456`
- event `742c3fc71843f985` (mathematical_residual, task status `unsupported`, logical status `not-refuted`) via `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/close-after-xcii457`
- negative knowledge `262769c80deebfff`: a memory destination without a typed stored-limb address cannot be lifted into the carry recurrence (authority `empirical_strategy_failure`, may_exclude=False)
- negative knowledge `92152724023468a4`: requiring a nested phase pair leaves disjoint sequential phases unassembled in the madd answer path (authority `empirical_strategy_failure`, may_exclude=False)
- established `resolved_by` mechanism recorded: `2f147c56a505cd0c` -> `0de24003b469fc87`, `0de24003b469fc87` -> `742c3fc71843f985`

## 6. Inputs and provenance

| Input | sha256 | bytes |
|---|---|---:|
| `coverage` | `91a805275a532235b97120e397c9f6da28df0f2301dc871bba95dac7c144be10` | 108426 |
| `coverage_by_family` | `242ae2696c54cc1dc4e54dcc6e21f6a915335bb9780936a427d2afdb9276ea7b` | 2612 |
| `coverage_by_op` | `97b73b5c10d38d81830a245abefbf1d25174a4843f4078cebbe5dcf0ba6080f4` | 1419 |
| `coverage_summary` | `bd8501756760e675c47cf4b6a07c6a750eb08856d9d96633ec90f2066d280201` | 2863 |
| `failure_index` | `30d9be3250b926e595f2faae308e2e403c62787607466539ba04129459294ba1` | 13045 |
| `failure_store` (records) | `046471b1e6cad55fdd768e66dd4dcfa59efa75f32c0b763f664022812454424d` | 26 records |
| `priors` | `1ae4fe4f73baf044ec5e6f0e3da3bcd11c16cc0aae9c604f705e436575ad7561` | 2151 |

The failure index is additionally checked against every content-addressed record (file name must equal SHA-256 of its bytes). The `xcii464` 50-variant manifest is not read: it is a generality experiment, not coverage.

## 7. Boundary

Advisory scheduling output only. No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or frozen file is read for writes or changed. No network, cargo or HOL run is involved.
